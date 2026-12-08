use std::{collections::HashSet, sync::Arc};

use gpui::{Context, Window};
use gpui_component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use serde_json::{Value, json};
use toolbox_i18n::{Param, t, t_with};

use crate::protocol::failure;
use crate::{
    function_patch::PatchError,
    line_edits::{
        BuiltScript, FileEdit, PendingEdit, Refusal, file_edit, restored_block, restored_files,
    },
    mock_rules::{HTTP_OK, MockHeader, kept_headers_of},
    mocks::body_text,
    page::DebuggerPage,
    protocol::Reply,
    urls::path_of,
};

const SCRIPT_CONTENT_TYPE: &str = "text/javascript; charset=utf-8";

fn notify(
    kind: NotificationType,
    message: String,
    window: &mut Window,
    cx: &mut Context<DebuggerPage>,
) {
    let note = Notification::new().with_type(kind).message(message);
    window.push_notification(note, cx);
}

fn refusal_message(refusal: &Refusal) -> String {
    let lines = ("lines", Param::Text(&refusal.lines));
    match &refusal.reason {
        Some(PatchError::UnknownName(name)) => t_with(
            "debugger.lineEdit.unknownName",
            &[lines, ("name", Param::Text(name))],
        ),
        Some(PatchError::NameClash(name)) => t_with(
            "debugger.lineEdit.nameClash",
            &[lines, ("name", Param::Text(name))],
        ),
        Some(PatchError::Syntax(message)) => t_with(
            "debugger.lineEdit.syntaxError",
            &[lines, ("message", Param::Text(message))],
        ),
        Some(PatchError::NotInBundle) => t_with("debugger.lineEdit.notInBundle", &[lines]),
        _ => t_with("debugger.lineEdit.refused", &[lines]),
    }
}

fn notify_edit_failed(message: String, window: &mut Window, cx: &mut Context<DebuggerPage>) {
    window.push_notification(failure(t("debugger.lineEdit.failed"), message), cx);
}

impl DebuggerPage {
    /// The first edit of a script asks the browser for the script as built, and its map, before it can be served.
    pub(crate) fn submit_file_edit(
        &mut self,
        source_url: &str,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.sources.get(source_url) else {
            return;
        };
        let Some(script) = self.scripts.get(&source.script_id) else {
            return;
        };
        self.line_edits.pending = Some(PendingEdit {
            source_url: source_url.to_owned(),
            text,
            script_text: None,
        });
        if self.line_edits.built_scripts.contains_key(&script.url) {
            self.finish_edit(window, cx);
            return;
        }
        let script_id = script.script_id.clone();
        self.call_in_tab(
            Reply::BuiltScript,
            "Debugger.getScriptSource",
            json!({ "scriptId": script_id }),
        );
    }

    fn pending_script_url(&self) -> Option<String> {
        let pending = self.line_edits.pending.as_ref()?;
        let source = self.sources.get(&pending.source_url)?;
        Some(self.scripts.get(&source.script_id)?.url.clone())
    }

    pub(crate) fn built_script_replied(
        &mut self,
        result: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = result.and_then(|result| result["scriptSource"].as_str());
        let (Some(text), Some(script_url)) = (text, self.pending_script_url()) else {
            self.edit_refused(window, cx);
            return;
        };
        let Some(map_url) = self.line_edits.map_urls.get(&script_url).cloned() else {
            self.keep_built_script(&script_url, text.to_owned(), None);
            self.finish_edit(window, cx);
            return;
        };
        if let Some(pending) = &mut self.line_edits.pending {
            pending.script_text = Some(text.to_owned());
        }
        self.fetch_in_page(Reply::BuiltMap, &map_url);
    }

    pub(crate) fn built_map_replied(
        &mut self,
        map_text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let script_text = self
            .line_edits
            .pending
            .as_mut()
            .and_then(|pending| pending.script_text.take());
        let (Some(script_text), Some(script_url)) = (script_text, self.pending_script_url()) else {
            self.edit_refused(window, cx);
            return;
        };
        self.keep_built_script(
            &script_url,
            script_text,
            map_text.filter(|text| !text.is_empty()),
        );
        self.finish_edit(window, cx);
    }

    fn keep_built_script(&mut self, script_url: &str, text: String, map_text: Option<String>) {
        let mappings = self
            .scripts
            .values()
            .find(|script| script.url == script_url)
            .and_then(|script| script.mappings.clone())
            .unwrap_or_default();
        let map_url = self.line_edits.map_urls.get(script_url).cloned();
        let built = BuiltScript::new(text, mappings, (map_url, map_text));
        self.line_edits
            .built_scripts
            .insert(script_url.to_owned(), Arc::new(built));
    }

    fn edit_refused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.line_edits.pending = None;
        notify_edit_failed(t("debugger.commandFailed"), window, cx);
    }

    /// Off the main thread: compiling an edited function parses the whole bundle.
    /// shortcut: code edited outside a function is not checked to parse until a load runs it, compile it first if
    /// broken edits turn out common.
    fn finish_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.line_edits.pending.take() else {
            return;
        };
        let (Some(source), Some(script_url)) = (
            self.sources.get(&pending.source_url).cloned(),
            self.script_url_of(&pending.source_url),
        ) else {
            return;
        };
        let compiled = self.line_edits.built_source_lines(&source);
        let Some(built) = self.line_edits.built_scripts.get(&script_url).cloned() else {
            return;
        };
        let all = self.line_edits.edits.clone();
        let editing = cx.background_executor().spawn(async move {
            file_edit(
                (&source, &built, &script_url),
                &compiled,
                &all,
                &pending.text,
            )
            .map(|edit| (edit, script_url))
        });
        cx.spawn_in(window, async move |page, cx| {
            let edit = editing.await;
            page.update_in(cx, |page, window, cx| page.edit_finished(edit, window, cx))
                .ok();
        })
        .detach();
    }

    fn edit_finished(
        &mut self,
        edit: Result<(FileEdit, String), Refusal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match edit {
            Ok((edit, script_url)) => {
                self.apply_edit(edit, &[script_url], cx);
                self.keep_edits(window, cx);
                self.file_editor = None;
                notify(
                    NotificationType::Success,
                    t("debugger.lineEdit.edited"),
                    window,
                    cx,
                );
            }
            Err(refusal) => notify_edit_failed(refusal_message(&refusal), window, cx),
        }
        cx.notify();
    }

    fn script_url_of(&self, source_url: &str) -> Option<String> {
        let source = self.sources.get(source_url)?;
        Some(self.scripts.get(&source.script_id)?.url.clone())
    }

    pub(crate) fn apply_edit(
        &mut self,
        edit: FileEdit,
        script_urls: &[String],
        cx: &mut Context<Self>,
    ) {
        self.line_edits.edits = edit.next;
        for script_url in script_urls {
            self.serve(script_url, cx);
        }
        self.apply_fetch_patterns();
        self.line_edits.is_reload_pending = true;
        crate::line_edit::with_edited_lines(&mut self.sources, &edit.shown);
        for shown in &edit.shown {
            self.colors.remove(&shown.source_url);
        }
        self.code_search.mark_stale();
    }

    fn serve(&mut self, script_url: &str, cx: &mut Context<Self>) {
        let Some(serving) = self.line_edits.serving(script_url) else {
            self.line_edits.serving.remove(script_url);
            return;
        };
        let task = cx.spawn(async move |page, cx| {
            let script_url = serving.script_url.clone();
            let overrides = cx
                .background_executor()
                .spawn(async move { serving.overrides() })
                .await;
            page.update(cx, |page, _| {
                page.line_edits.serving.remove(&script_url);
                page.line_edits.overrides.extend(overrides);
                page.apply_fetch_patterns();
            })
            .ok();
        });
        self.line_edits.serving.insert(script_url.to_owned(), task);
    }

    pub(crate) fn restore_files(
        &mut self,
        source_urls: &HashSet<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edit = restored_files(&self.line_edits.edits, source_urls);
        self.apply_restored(edit, "debugger.lineEdit.restoredAll", window, cx);
    }

    pub(crate) fn restore_block(
        &mut self,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = self.shown_source().map(|source| source.url.clone()) else {
            return;
        };
        if let Some(edit) = restored_block(&self.line_edits.edits, &url, line) {
            self.apply_restored(edit, "debugger.lineEdit.restored", window, cx);
        }
    }

    fn apply_restored(
        &mut self,
        edit: FileEdit,
        message_key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let script_urls: Vec<String> = edit
            .shown
            .iter()
            .map(|edit| edit.script_url.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        self.apply_edit(edit, &script_urls, cx);
        self.keep_edits(window, cx);
        notify(NotificationType::Success, t(message_key), window, cx);
        cx.notify();
    }

    /// The edited script is checked against the server's response first: a file that changed since keeps its own
    /// code, and its edits are dropped.
    pub(crate) fn receive_overrides(&mut self, method: &str, params: &Value) -> bool {
        let url = params["request"]["url"].as_str().unwrap_or_default();
        let status = params["responseStatusCode"].as_u64();
        if method != "Fetch.requestPaused"
            || status.is_none()
            || !self.line_edits.overrides.contains_key(url)
        {
            return false;
        }
        let request_id = params["requestId"].as_str().unwrap_or_default().to_owned();
        if status != Some(u64::from(HTTP_OK)) {
            self.continue_request(&request_id);
            return true;
        }
        let real_headers: Vec<(String, String)> = params["responseHeaders"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|header| {
                let text = |key: &str| header[key].as_str().unwrap_or_default().to_owned();
                (text("name"), text("value"))
            })
            .collect();
        let reply = Reply::OverrideBody {
            request_id: request_id.clone(),
            url: url.to_owned(),
            headers: kept_headers_of(&real_headers),
        };
        self.call_in_tab(
            reply,
            "Fetch.getResponseBody",
            json!({ "requestId": request_id }),
        );
        true
    }

    pub(crate) fn continue_request(&mut self, request_id: &str) {
        self.call_in_tab(
            Reply::Ignored,
            "Fetch.continueRequest",
            json!({ "requestId": request_id }),
        );
    }

    pub(crate) fn override_body_replied(
        &mut self,
        (request_id, url, mut headers): (&str, &str, Vec<MockHeader>),
        result: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = result.and_then(body_text);
        let Some(served) = self
            .line_edits
            .overrides
            .get(url)
            .filter(|kept| body.as_deref() == Some(kept.original()))
            .map(|kept| Arc::clone(&kept.served))
        else {
            self.continue_request(request_id);
            self.drop_stale(url, window, cx);
            return;
        };
        if !headers
            .iter()
            .any(|header| header.name.eq_ignore_ascii_case("content-type"))
        {
            headers.push(MockHeader {
                name: "Content-Type".to_owned(),
                value: SCRIPT_CONTENT_TYPE.to_owned(),
            });
        }
        self.call_in_tab(
            Reply::Ignored,
            "Fetch.fulfillRequest",
            json!({
                "requestId": request_id,
                "responseCode": HTTP_OK,
                "responseHeaders": headers,
                "body": &*served,
            }),
        );
    }

    fn drop_stale(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(script_url) = self.line_edits.drop_stale(url) else {
            return;
        };
        self.apply_fetch_patterns();
        self.keep_edits(window, cx);
        let file = path_of(&script_url);
        let message = t_with(
            "debugger.storedEdits.stale",
            &[("file", Param::Text(&file))],
        );
        notify(NotificationType::Warning, message, window, cx);
        cx.notify();
    }

    /// A page paused in the debugger would wait there through the reload. The cache is skipped: the browser keeps the
    /// edited script it was served, and a 304 for the server's own would bring the edit back after an undo.
    pub(crate) fn reload_page(&mut self) {
        if self.frames.is_some() {
            self.call_in_tab(Reply::Ignored, "Debugger.resume", json!({}));
        }
        self.call_in_tab(
            Reply::Ignored,
            "Page.reload",
            json!({ "ignoreCache": true }),
        );
    }
}
