use gpui::{
    AppContext as _, ClickEvent, ClipboardItem, Context, Div, Entity, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Editor, EditorState},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    notification::{Notification, NotificationType},
};
use gpui_kit_assets::IconName;
use serde_json::{Value, json};
use toolbox_i18n::t;
use toolbox_theme::{MONO_FONT, Palette, REM, TINT_EMPHASIS};

use crate::{
    copy_formats::{CopyFormat, copy_text, replay_expression},
    files::TEXT_XS,
    network::Body,
    network_requests::{NetworkRequest, pretty_body},
    page::DebuggerPage,
    protocol::Reply,
};

const EDITOR_HEIGHT: f32 = 16. * REM;
const EDITOR_RADIUS: f32 = 0.375 * REM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyChoice {
    Format(CopyFormat),
    Response,
}

/// The replay waited for: the next request to the same URL with the same method.
/// shortcut: a page polling that address may be taken for it, tag the request if that turns up.
pub struct ReplayWait {
    url: String,
    method: String,
}

pub(crate) fn can_copy_response(request: &NetworkRequest) -> bool {
    request.finished_at.is_some() && request.failure.is_none() && request.has_readable_body()
}

fn copy_label(format: CopyFormat) -> String {
    t(&format!("debugger.network.copyFormats.{}", format.key()))
}

fn finish_copy(text: Result<String, String>, window: &mut Window, cx: &mut Context<DebuggerPage>) {
    let note = match text {
        Ok(text) => {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            Notification::success(t("debugger.network.copied"))
        }
        Err(message) => Notification::new()
            .with_type(NotificationType::Error)
            .title(t("debugger.network.copyFailed"))
            .message(message),
    };
    window.push_notification(note, cx);
}

/// The menu of copy formats, then the response, for a request the page may not have open.
pub(crate) fn copy_menu(
    menu: PopupMenu,
    (request_id, can_copy_response): (&str, bool),
    page: &gpui::WeakEntity<DebuggerPage>,
) -> PopupMenu {
    let item = |label: String, choice: CopyChoice| {
        let (page, request_id) = (page.clone(), request_id.to_owned());
        PopupMenuItem::new(label).on_click(move |_, window, cx| {
            page.update(cx, |page, cx| {
                page.copy_request(&request_id, choice, window, cx)
            })
            .ok();
        })
    };
    let formats =
        CopyFormat::ALL.map(|format| item(copy_label(format), CopyChoice::Format(format)));
    let response =
        item(t("debugger.network.copyResponse"), CopyChoice::Response).disabled(!can_copy_response);
    formats
        .into_iter()
        .fold(menu, PopupMenu::item)
        .separator()
        .item(response)
}

impl DebuggerPage {
    /// The posted body and the response are asked of the browser at copy time, so a row copies without being opened.
    pub(crate) fn copy_request(
        &mut self,
        request_id: &str,
        choice: CopyChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.network.requests.get(request_id).cloned() else {
            return;
        };
        let reply = Reply::Copy {
            request_id: request_id.to_owned(),
            choice,
        };
        match choice {
            CopyChoice::Response if !can_copy_response(&request) => {
                finish_copy(Err(t("debugger.network.noBody")), window, cx)
            }
            CopyChoice::Response => self.call_in_tab(
                reply,
                "Network.getResponseBody",
                json!({ "requestId": request_id }),
            ),
            CopyChoice::Format(_) if request.has_post_data && request.post_data.is_none() => self
                .call_in_tab(
                    reply,
                    "Network.getRequestPostData",
                    json!({ "requestId": request_id }),
                ),
            CopyChoice::Format(format) => {
                let text = copy_text(format, &request, request.post_data.as_deref());
                finish_copy(Ok(text), window, cx);
            }
        }
    }

    pub(crate) fn copy_replied(
        &mut self,
        (request_id, choice): (&str, CopyChoice),
        result: Result<&Value, &str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let request = self.network.requests.get(request_id);
        let text = match (choice, result, request) {
            (_, Err(message), _) => Err(message.to_owned()),
            (_, Ok(_), None) => Err(t("debugger.network.unavailable")),
            (CopyChoice::Response, Ok(result), _) if result["base64Encoded"] == true => {
                Err(t("debugger.network.noBody"))
            }
            (CopyChoice::Response, Ok(result), _) => {
                Ok(result["body"].as_str().unwrap_or_default().to_owned())
            }
            (CopyChoice::Format(format), Ok(result), Some(request)) => {
                Ok(copy_text(format, request, result["postData"].as_str()))
            }
        };
        finish_copy(text, window, cx);
    }

    fn posted_text(&self) -> Option<String> {
        match &self.network.posted {
            Some(Body::Text(text)) => Some(text.raw.clone()),
            _ => None,
        }
    }

    /// A request that posted a body opens it in an editor first; any other is sent again at once.
    fn start_replay(
        &mut self,
        request: &NetworkRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !request.has_post_data {
            self.replay(request, None);
            return;
        }
        let text = pretty_body(&self.posted_text().unwrap_or_default()).0;
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .soft_wrap(false)
                .folding(false)
                .indent_guides(false)
        });
        editor.update(cx, |editor, cx| editor.set_value(text, window, cx));
        self.network.body_editor = Some(editor);
        cx.notify();
    }

    fn replay(&mut self, request: &NetworkRequest, body: Option<&str>) {
        self.network.replay_wait = Some(ReplayWait {
            url: request.url.clone(),
            method: request.method.clone(),
        });
        self.call_in_tab(
            Reply::Replay,
            "Runtime.evaluate",
            json!({ "expression": replay_expression(request, body) }),
        );
    }

    pub(crate) fn replay_refused(
        &mut self,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.network.replay_wait = None;
        let note = Notification::new()
            .with_type(NotificationType::Error)
            .title(t("debugger.network.replayFailed"))
            .message(message.to_owned());
        window.push_notification(note, cx);
        cx.notify();
    }

    /// The replay found among the requests the page sends is opened.
    pub(crate) fn notice_replay(&mut self, method: &str, params: &Value, cx: &mut Context<Self>) {
        let Some(wait) = &self.network.replay_wait else {
            return;
        };
        let request = &params["request"];
        let is_replay = method == "Network.requestWillBeSent"
            && request["url"] == wait.url.as_str()
            && request["method"] == wait.method.as_str();
        let Some(request_id) = params["requestId"].as_str().filter(|_| is_replay) else {
            return;
        };
        self.network.replay_wait = None;
        self.network.replayed_ids.insert(request_id.to_owned());
        self.show_request(request_id, cx);
    }

    fn format_body(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.network.body_editor.clone() else {
            return;
        };
        let (text, is_json) = pretty_body(&editor.read(cx).value());
        if !is_json {
            let note = Notification::new()
                .with_type(NotificationType::Error)
                .title(t("debugger.network.invalidJson"));
            window.push_notification(note, cx);
            return;
        }
        editor.update(cx, |editor, cx| editor.set_value(text, window, cx));
    }

    fn send_edited_body(&mut self, request: &NetworkRequest, cx: &mut Context<Self>) {
        let Some(editor) = &self.network.body_editor else {
            return;
        };
        let body = editor.read(cx).value().to_string();
        self.replay(request, Some(&body));
        cx.notify();
    }

    /// Paused, the page would not finish the request, so replay waits for it to run.
    pub(crate) fn render_request_actions(
        &self,
        request: &NetworkRequest,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_paused = self.is_paused();
        let is_blocked = is_paused || self.network.replay_wait.is_some();
        let is_body_missing = request.has_post_data && self.posted_text().is_none();
        let replay_title = t(if is_paused {
            "debugger.network.replayPaused"
        } else {
            "debugger.network.replayTitle"
        });
        let replayed = request.clone();
        let replay = Button::new("network-replay")
            .outline()
            .xsmall()
            .icon(Icon::new(IconName::RotateCw))
            .label(t("debugger.network.replay"))
            .tooltip(replay_title)
            .disabled(is_blocked || is_body_missing || self.network.body_editor.is_some())
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.start_replay(&replayed, window, cx)
            }));
        div()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .gap(px(0.375 * REM))
            .child(replay)
            .child(self.render_copy_buttons(request, cx))
    }

    /// The button copies as cURL for bash; the menu holds the other formats, as the browser's own "Copy" does.
    fn render_copy_buttons(
        &self,
        request: &NetworkRequest,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let request_id = request.request_id.clone();
        let menu_target = (request.request_id.clone(), can_copy_response(request));
        let page = cx.entity().downgrade();
        div()
            .flex()
            .child(
                Button::new("network-copy-curl")
                    .outline()
                    .xsmall()
                    .rounded_r_none()
                    .icon(Icon::new(IconName::Copy))
                    .label(copy_label(CopyFormat::CurlBash))
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        let choice = CopyChoice::Format(CopyFormat::CurlBash);
                        page.copy_request(&request_id, choice, window, cx)
                    })),
            )
            .child(
                Button::new("network-copy-formats")
                    .outline()
                    .xsmall()
                    .rounded_l_none()
                    .border_l_0()
                    .icon(Icon::new(IconName::ChevronDown))
                    .tooltip(t("debugger.network.moreFormats"))
                    .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |menu, _, _| {
                        copy_menu(menu, (&menu_target.0, menu_target.1), &page)
                    }),
            )
    }

    pub(crate) fn render_body_editor(
        &self,
        editor: &Entity<EditorState>,
        request: &NetworkRequest,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_sending = self.network.replay_wait.is_some() || self.is_paused();
        let sent = request.clone();
        let header =
            div()
                .flex()
                .items_center()
                .gap(px(0.25 * REM))
                .text_color(palette.muted_foreground)
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(t("debugger.network.bodyEditor")),
                )
                .child(
                    Button::new("network-format-body")
                        .outline()
                        .xsmall()
                        .icon(Icon::new(IconName::WandSparkles))
                        .label(t("debugger.network.format"))
                        .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                            page.format_body(window, cx)
                        })),
                );
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(0.375 * REM))
            .child(
                Button::new("network-cancel-body")
                    .ghost()
                    .xsmall()
                    .label(t("debugger.network.cancel"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.network.body_editor = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("network-send-body")
                    .primary()
                    .xsmall()
                    .icon(Icon::new(IconName::Send))
                    .label(t("debugger.network.send"))
                    .disabled(is_sending)
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.send_edited_body(&sent, cx)
                    })),
            );
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(0.375 * REM))
            .child(header)
            .child(
                Editor::new(editor)
                    .h(px(EDITOR_HEIGHT))
                    .rounded(px(EDITOR_RADIUS))
                    .border_color(palette.border)
                    .bg(palette.muted.opacity(TINT_EMPHASIS))
                    .font_family(MONO_FONT)
                    .text_size(px(TEXT_XS)),
            )
            .child(footer)
    }
}
