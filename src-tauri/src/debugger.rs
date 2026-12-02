use std::fs;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tungstenite::{Message, WebSocket};

/// How long a read waits before the loop looks for messages to send.
const READ_WAIT: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Browser {
    Edge,
    Chrome,
}

impl Browser {
    fn user_data(self, local_app_data: &Path) -> PathBuf {
        match self {
            Browser::Edge => local_app_data.join(r"Microsoft\Edge\User Data"),
            Browser::Chrome => local_app_data.join(r"Google\Chrome\User Data"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum DebugEvent {
    Message { text: String },
    Closed,
}

/// The way to the socket of the connected browser, if any; replacing it closes the older connection.
#[derive(Default)]
pub struct DebugConnection(Mutex<Option<Sender<String>>>);

impl DebugConnection {
    pub fn send(&self, text: String) -> Result<(), String> {
        let outgoing = self.0.lock().map_err(|_| "unknown".to_owned())?;

        outgoing
            .as_ref()
            .and_then(|outgoing| outgoing.send(text).ok())
            .ok_or_else(|| "not-connected".to_owned())
    }

    pub fn replace(&self, outgoing: Option<Sender<String>>) {
        if let Ok(mut current) = self.0.lock() {
            *current = outgoing;
        }
    }
}

/// Chromium writes the port on the first line and the browser's socket path on the second, while remote
/// debugging is on (`edge://inspect/#remote-debugging`).
pub fn socket_address(browser: Browser, local_app_data: &Path) -> Result<(u16, String), String> {
    let port_file = browser.user_data(local_app_data).join("DevToolsActivePort");

    fs::read_to_string(port_file)
        .ok()
        .and_then(|text| parse_port_file(&text))
        .ok_or_else(|| "debugging-off".to_owned())
}

fn parse_port_file(text: &str) -> Option<(u16, String)> {
    let mut lines = text.lines();
    let port = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();

    path.starts_with('/').then(|| (port, path.to_owned()))
}

/// Blocks until the browser accepts, which waits for the user to allow the connection.
pub fn connect(port: u16, path: &str) -> Result<WebSocket<TcpStream>, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|_| "debugging-off".to_owned())?;
    let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{port}{path}"), stream)
        .map_err(|_| "connection-refused".to_owned())?;

    // Set after the handshake: a timeout during it would end the wait for the user's answer.
    socket
        .get_ref()
        .set_read_timeout(Some(READ_WAIT))
        .map_err(|_| "unknown".to_owned())?;
    Ok(socket)
}

/// Runs until the socket closes or every sender of `outgoing` is dropped.
pub fn pump(
    socket: &mut WebSocket<TcpStream>,
    outgoing: &Receiver<String>,
    emit: &dyn Fn(DebugEvent),
) {
    while send_waiting(socket, outgoing) {
        match socket.read() {
            Ok(Message::Text(text)) => emit(DebugEvent::Message {
                text: text.to_string(),
            }),
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }

    emit(DebugEvent::Closed);
}

fn send_waiting(socket: &mut WebSocket<TcpStream>, outgoing: &Receiver<String>) -> bool {
    loop {
        match outgoing.try_recv() {
            Ok(text) => {
                if socket.send(Message::text(text)).is_err() {
                    return false;
                }
            }
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                let _ = socket.close(None);
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::mpsc::channel;
    use std::thread;

    use super::*;

    #[test]
    fn reads_the_port_and_path_chromium_writes() {
        let text = "9222\n/devtools/browser/abc-123\n";

        assert_eq!(
            parse_port_file(text),
            Some((9222, "/devtools/browser/abc-123".to_owned()))
        );
        assert_eq!(parse_port_file("9222\n"), None);
        assert_eq!(parse_port_file("port\n/devtools/browser/x"), None);
    }

    #[test]
    fn says_debugging_is_off_without_the_port_file() {
        let folder = tempfile::tempdir().unwrap();

        assert_eq!(
            socket_address(Browser::Edge, folder.path()).unwrap_err(),
            "debugging-off"
        );

        let user_data = folder.path().join(r"Microsoft\Edge\User Data");
        fs::create_dir_all(&user_data).unwrap();
        fs::write(
            user_data.join("DevToolsActivePort"),
            "1234\r\n/devtools/browser/b\r\n",
        )
        .unwrap();

        assert_eq!(
            socket_address(Browser::Edge, folder.path()).unwrap(),
            (1234, "/devtools/browser/b".to_owned())
        );
    }

    #[test]
    fn relays_messages_both_ways_and_closes_when_dropped() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = thread::spawn(move || {
            let mut socket = tungstenite::accept(listener.accept().unwrap().0).unwrap();

            while let Ok(message) = socket.read() {
                if message.is_text() {
                    socket.send(message).unwrap();
                }
            }
        });
        let mut socket = connect(port, "/devtools/browser/test").unwrap();
        let (outgoing, receiver) = channel();
        let received = Mutex::new(Vec::new());
        let emit = |event: DebugEvent| {
            if let DebugEvent::Message { text } = event {
                received.lock().unwrap().push(text);
            }
        };

        outgoing.send("one".to_owned()).unwrap();
        outgoing.send("two".to_owned()).unwrap();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(outgoing);
        });
        pump(&mut socket, &receiver, &emit);
        stopper.join().unwrap();
        echo.join().unwrap();

        assert_eq!(received.into_inner().unwrap(), ["one", "two"]);
    }
}
