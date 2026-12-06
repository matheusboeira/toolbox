use std::{
    future::poll_fn,
    mem,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    task::{Poll, Waker},
    thread,
};

use gpui::{AsyncWindowContext, Context, Task, WeakEntity, Window};
use serde_json::{Value, json};
use toolbox_core::debugger::{self, Browser, BrowserLink, DebugEvent, Profile};

use crate::page::DebuggerPage;

/// The Tauri app's identifier: its dedicated browser profiles live under it, so both apps share their logins.
const APP_IDENTIFIER: &str = "com.toolbox.desktop";

/// What the pump thread hands to the window, parsed already: messages since the last read, and whether the browser
/// went away. The pump wakes the reading as soon as it adds anything, so nothing polls.
#[derive(Default)]
struct Inbox {
    messages: Vec<Incoming>,
    is_closed: bool,
    reader: Option<Waker>,
}

/// The way to the connected browser. Dropping it closes the connection; a browser the app started then quits.
pub struct Link {
    outgoing: Sender<String>,
    next_id: u64,
    _reading: Task<()>,
}

impl Link {
    /// Sends a command and returns the id its answer carries. A failed send needs no answer here: the pump then
    /// reports the connection closed.
    pub fn send(&mut self, method: &str, params: Value, session_id: Option<&str>) -> u64 {
        self.next_id += 1;
        let mut message = json!({ "id": self.next_id, "method": method, "params": params });
        if let Some(session_id) = session_id {
            message["sessionId"] = json!(session_id);
        }
        let _ = self.outgoing.send(message.to_string());
        self.next_id
    }
}

fn user_data(browser: Browser, profile: Profile) -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "debugging-off".to_owned())?;
    Ok(match profile {
        Profile::Main => browser.main_user_data(&local_app_data),
        Profile::Dedicated => browser.dedicated_user_data(&local_app_data.join(APP_IDENTIFIER)),
    })
}

/// Opens the browser off the main thread, since it may wait for the user to allow the connection.
pub fn open(
    browser: Browser,
    profile: Profile,
    url: Option<String>,
    window: &mut Window,
    cx: &mut Context<DebuggerPage>,
) -> Task<()> {
    let opening = cx.background_executor().spawn(async move {
        let user_data = user_data(browser, profile)?;
        debugger::open_link(browser, profile, &user_data, url.as_deref())
    });
    cx.spawn_in(window, async move |page, cx| {
        let link = opening.await;
        page.update_in(cx, |page, window, cx| page.linked(link, window, cx))
            .ok();
    })
}

/// Starts the pump on a thread of its own and the reading of what it receives.
pub fn start(link: BrowserLink, window: &mut Window, cx: &mut Context<DebuggerPage>) -> Link {
    let (outgoing, receiver) = mpsc::channel();
    let inbox = Arc::new(Mutex::new(Inbox::default()));
    let pump_inbox = Arc::clone(&inbox);
    thread::spawn(move || {
        link.pump(receiver, &|event| {
            let incoming = match &event {
                DebugEvent::Message { text } => parse_incoming(text),
                DebugEvent::Closed => None,
            };
            let mut inbox = pump_inbox.lock().expect("the inbox lock");
            match event {
                DebugEvent::Message { .. } => inbox.messages.extend(incoming),
                DebugEvent::Closed => inbox.is_closed = true,
            }
            if let Some(reader) = inbox.reader.take() {
                reader.wake();
            }
        });
    });
    let reading = cx.spawn_in(window, async move |page, cx| {
        read_inbox(page, inbox, cx).await
    });

    Link {
        outgoing,
        next_id: 0,
        _reading: reading,
    }
}

async fn read_inbox(
    page: WeakEntity<DebuggerPage>,
    inbox: Arc<Mutex<Inbox>>,
    cx: &mut AsyncWindowContext,
) {
    loop {
        let (messages, is_closed) = poll_fn(|context| {
            let mut inbox = inbox.lock().expect("the inbox lock");
            if inbox.messages.is_empty() && !inbox.is_closed {
                inbox.reader = Some(context.waker().clone());
                return Poll::Pending;
            }
            Poll::Ready((mem::take(&mut inbox.messages), inbox.is_closed))
        })
        .await;
        let is_shown = page.update_in(cx, |page, window, cx| {
            let mut is_changed = is_closed;
            for incoming in messages {
                is_changed |= page.receive(incoming, window, cx);
            }
            if is_closed {
                page.closed(cx);
            }
            if is_changed {
                cx.notify();
            }
        });
        if is_closed || is_shown.is_err() {
            return;
        }
    }
}

/// A message from the browser: the answer to a command, or an event of the attached tab.
pub enum Incoming {
    Answer {
        id: u64,
        result: Result<Value, String>,
    },
    Event {
        method: String,
        params: Value,
        session_id: Option<String>,
    },
}

pub fn parse_incoming(text: &str) -> Option<Incoming> {
    let mut message: Value = serde_json::from_str(text).ok()?;
    if let Some(id) = message["id"].as_u64() {
        let result = match message.get("error") {
            Some(error) => Err(error["message"].as_str().unwrap_or_default().to_owned()),
            None => Ok(message["result"].take()),
        };
        return Some(Incoming::Answer { id, result });
    }
    Some(Incoming::Event {
        method: message["method"].as_str()?.to_owned(),
        session_id: message["sessionId"].as_str().map(str::to_owned),
        params: message["params"].take(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_answers_from_events() {
        let answer = parse_incoming(r#"{"id":3,"result":{"sessionId":"S"}}"#);
        assert!(
            matches!(answer, Some(Incoming::Answer { id: 3, result: Ok(result) }) if result["sessionId"] == "S")
        );

        let failure = parse_incoming(r#"{"id":4,"error":{"code":-32000,"message":"No target"}}"#);
        assert!(
            matches!(failure, Some(Incoming::Answer { result: Err(message), .. }) if message == "No target")
        );

        let event = parse_incoming(r#"{"method":"Debugger.resumed","params":{},"sessionId":"S"}"#);
        assert!(
            matches!(event, Some(Incoming::Event { method, session_id: Some(_), .. }) if method == "Debugger.resumed")
        );
    }
}
