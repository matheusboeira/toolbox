use gpui::{
    ClickEvent, Context, Div, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::Editor,
    notification::{Notification, NotificationType},
    switch::Switch,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use serde_json::{Value, json};
use toolbox_i18n::{t, t_with};
use toolbox_theme::{CONTROL_RADIUS, MONO_FONT, Palette, REM, TINT_EMPHASIS, TINT_LIGHT};

use crate::{
    mock_editor::{BODY_HEIGHT, BOX_RADIUS, ICON_SIZE, LABEL_TEXT, MockEditor, editor_of},
    mock_rules::is_response_rule,
    mock_script::{ScriptCall, run_mock_script, script_header},
    mocks::body_text,
    network_actions::can_copy_response,
    network_requests::{NetworkRequest, pretty_body, request_name},
    page::DebuggerPage,
    protocol::Reply,
};

const TEST_RESULT_HEIGHT: f32 = 15. * REM;
/// Where the editor starts its text when it shows no line numbers, so the fixed lines line up with the code.
const SCRIPT_TEXT_INSET: f32 = 0.5 * REM;

/// What the script gave for one call the page made, shown until it is closed or run again.
pub struct ScriptTest {
    request: String,
    text: String,
    is_failed: bool,
}

fn hint(text: String, palette: &Palette) -> Div {
    div()
        .text_size(px(LABEL_TEXT))
        .text_color(palette.muted_foreground)
        .child(text)
}

impl DebuggerPage {
    /// Runs the script on the last call the rule takes that the page really made, with its real answer when the
    /// rule calls the API, as the next call would get it.
    pub(crate) fn test_mock_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.mocks.editor else {
            return;
        };
        let draft = editor.draft(cx);
        let matches = self.matching_requests(&draft);
        let request = matches
            .iter()
            .find(|request| !self.mocks.mocked_ids.contains(&request.request_id))
            .or(matches.first());
        let Some(request) = request else {
            let note = Notification::new()
                .with_type(NotificationType::Error)
                .title(t("debugger.mocks.test.noRequest"));
            window.push_notification(note, cx);
            return;
        };
        let request_id = request.request_id.clone();
        if !is_response_rule(&draft) || !can_copy_response(request) {
            self.run_script_test(&request_id, None, cx);
            return;
        }
        self.call_in_tab(
            Reply::MockTestBody {
                request_id: request_id.clone(),
            },
            "Network.getResponseBody",
            json!({ "requestId": request_id }),
        );
    }

    pub(crate) fn mock_test_body_replied(
        &mut self,
        request_id: &str,
        result: Option<&Value>,
        cx: &mut Context<Self>,
    ) {
        let body = result.and_then(body_text);
        self.run_script_test(request_id, body, cx);
    }

    fn run_script_test(
        &mut self,
        request_id: &str,
        real_body: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(request)) =
            (&self.mocks.editor, self.network.requests.get(request_id))
        else {
            return;
        };
        let script = editor.script.read(cx).value().to_string();
        let request: NetworkRequest = request.clone();
        cx.spawn(async move |page, cx| {
            let name = request_name(&request.url);
            let answer = cx
                .background_executor()
                .spawn(async move {
                    run_mock_script(&script, &script_call_of(&request, real_body.as_deref()))
                })
                .await;
            page.update(cx, |page, cx| {
                if let Some(editor) = editor_of(page) {
                    editor.test = Some(ScriptTest {
                        request: name,
                        is_failed: answer.is_err(),
                        text: answer.map_or_else(|error| error, |body| pretty_body(&body).0),
                    });
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn render_script_fields(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let call_api_hint = if editor.is_calling_api {
            "debugger.mocks.callApiOn"
        } else {
            "debugger.mocks.callApiOff"
        };
        let error = self.mocks.script_errors.get(&editor.rule.id);
        div()
            .flex()
            .flex_col()
            .gap(px(0.375 * REM))
            .when(editor.is_expanded, |fields| fields.flex_1().min_h_0())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(0.5 * REM))
                    .child(
                        Switch::new("mock-call-api")
                            .small()
                            .checked(editor.is_calling_api)
                            .on_click(cx.listener(|page, is_on: &bool, _, cx| {
                                if let Some(editor) = editor_of(page) {
                                    editor.is_calling_api = *is_on;
                                }
                                cx.notify();
                            })),
                    )
                    .child(t("debugger.mocks.callApi")),
            )
            .child(hint(t(call_api_hint), palette))
            .child(render_script_field(editor, palette))
            .child(match error {
                Some(message) => div()
                    .text_size(px(LABEL_TEXT))
                    .text_color(palette.destructive)
                    .child(t_with(
                        "debugger.mocks.scriptFailed",
                        &[("message", message.as_str().into())],
                    )),
                None => hint(t("debugger.mocks.scriptResult"), palette),
            })
            .children(
                editor
                    .test
                    .as_ref()
                    .map(|test| render_test_result(test, palette, cx)),
            )
    }
}

/// The function's first and last lines sit inside the field, as the web UI's, but only its body can be edited.
fn render_script_field(editor: &MockEditor, palette: &Palette) -> Div {
    let fixed_line = |text: String| {
        div()
            .flex_shrink_0()
            .px(px(SCRIPT_TEXT_INSET))
            .py(px(0.25 * REM))
            .text_color(palette.muted_foreground)
            .child(text)
    };
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(CONTROL_RADIUS))
        .border_1()
        .border_color(palette.border)
        .bg(palette.muted.opacity(TINT_EMPHASIS))
        .font_family(MONO_FONT)
        .text_size(px(LABEL_TEXT))
        .map(|field| {
            if editor.is_expanded {
                field.flex_1().min_h_0()
            } else {
                field.flex_shrink_0().h(px(BODY_HEIGHT))
            }
        })
        .child(fixed_line(script_header()))
        .child(
            div().flex_1().min_h_0().child(
                Editor::new(&editor.script)
                    .appearance(false)
                    .h_full()
                    .font_family(MONO_FONT)
                    .text_size(px(LABEL_TEXT)),
            ),
        )
        .child(fixed_line("}".to_owned()))
}

fn script_call_of<'a>(
    request: &'a NetworkRequest,
    response_body: Option<&'a str>,
) -> ScriptCall<'a> {
    ScriptCall {
        method: &request.method,
        url: &request.url,
        request_headers: &request.request_headers,
        request_body: request.post_data.as_deref(),
        response_headers: &request.response_headers,
        response_body,
    }
}

fn render_test_result(test: &ScriptTest, palette: &Palette, cx: &mut Context<DebuggerPage>) -> Div {
    let title: SharedString = t_with(
        "debugger.mocks.test.title",
        &[("request", test.request.as_str().into())],
    )
    .into();
    let tooltip = title.clone();
    let text = if test.text.is_empty() {
        t("debugger.mocks.test.empty")
    } else {
        test.text.clone()
    };
    let tint = if test.is_failed {
        palette.destructive
    } else {
        palette.muted
    };
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(0.25 * REM))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(0.25 * REM))
                .text_size(px(LABEL_TEXT))
                .text_color(palette.muted_foreground)
                .child(
                    div()
                        .id("mock-test-title")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                        .child(title),
                )
                .child(
                    Button::new("mock-test-close")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(IconName::X).size(px(ICON_SIZE)))
                        .tooltip(t("debugger.mocks.test.close"))
                        .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                            if let Some(editor) = editor_of(page) {
                                editor.test = None;
                            }
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .id("mock-test-text")
                .max_h(px(TEST_RESULT_HEIGHT))
                .overflow_y_scroll()
                .p(px(0.5 * REM))
                .rounded(px(BOX_RADIUS))
                .border_1()
                .border_color(if test.is_failed {
                    palette.destructive.opacity(TINT_EMPHASIS)
                } else {
                    palette.border
                })
                .bg(tint.opacity(TINT_LIGHT))
                .font_family(MONO_FONT)
                .text_size(px(LABEL_TEXT))
                .text_color(if test.is_failed {
                    palette.destructive
                } else {
                    palette.foreground
                })
                .child(text),
        )
}
