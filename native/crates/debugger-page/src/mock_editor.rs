use std::{cell::Cell, ops::Range, rc::Rc, time::Duration};

use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Disableable as _, Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{
        Editor, EditorState, Input, InputEvent, InputState, LineDecoration, LineDecorationProvider,
    },
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use search_page::match_style;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{
    ActivePalette as _, CONTROL_RADIUS, MONO_FONT, Palette, REM, TINT_EMPHASIS, TINT_STRONG,
};

use crate::{
    mock_rules::{
        BodyMode, MockHeader, MockMethod, MockRule, SCRIPT_TEMPLATE, does_rule_match,
        is_valid_status, json_error_line, part_range,
    },
    mock_script_editor::ScriptTest,
    network_requests::{NetworkRequest, pretty_body},
    page::DebuggerPage,
    target_menu::{MENU_GAP, menu_row},
};

/// The pause in typing before the body is checked for broken JSON.
const BODY_CHECK_DELAY: Duration = Duration::from_millis(250);
const MAX_SHOWN_MATCHES: usize = 5;
const METHOD_WIDTH: f32 = 6.5 * REM;
const MATCH_METHOD_WIDTH: f32 = 2.75 * REM;
pub(crate) const LABEL_TEXT: f32 = 0.7 * REM;
pub(crate) const BODY_HEIGHT: f32 = 14. * REM;
pub(crate) const BOX_RADIUS: f32 = 0.5 * REM;
pub(crate) const ICON_SIZE: f32 = 0.875 * REM;

/// A header being written: its name and value fields.
pub struct HeaderInputs {
    name: Entity<InputState>,
    value: Entity<InputState>,
}

/// The rule being edited. Nothing is kept until it is saved; `rule` is the rule as it was opened.
pub struct MockEditor {
    pub rule: MockRule,
    pub method: MockMethod,
    pub url_input: Entity<InputState>,
    pub status_input: Entity<InputState>,
    pub delay_input: Entity<InputState>,
    pub body: Entity<EditorState>,
    pub body_mode: BodyMode,
    pub script: Entity<EditorState>,
    pub is_calling_api: bool,
    pub test: Option<ScriptTest>,
    pub headers: Vec<HeaderInputs>,
    /// 1-based, shared with the body's line decoration.
    pub body_error_line: Rc<Cell<Option<usize>>>,
    pub is_expanded: bool,
    pub is_confirming_remove: bool,
    body_check: Option<Task<()>>,
    _changes: Vec<Subscription>,
}

fn field(value: &str, window: &mut Window, cx: &mut Context<DebuggerPage>) -> Entity<InputState> {
    let value = value.to_owned();
    cx.new(|cx| InputState::new(window, cx).default_value(value))
}

fn header_inputs(
    header: &MockHeader,
    window: &mut Window,
    cx: &mut Context<DebuggerPage>,
) -> HeaderInputs {
    HeaderInputs {
        name: field(&header.name, window, cx),
        value: field(&header.value, window, cx),
    }
}

impl MockEditor {
    pub fn new(rule: MockRule, window: &mut Window, cx: &mut Context<DebuggerPage>) -> Self {
        let url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("debugger.mocks.urlPartPlaceholder"))
                .default_value(rule.url_part.clone())
        });
        let status_input = field(&rule.status.to_string(), window, cx);
        let delay_input = field(&rule.delay_milliseconds.to_string(), window, cx);
        let body = code_editor("json", &rule.body, window, cx);
        let script = code_editor("javascript", &rule.script, window, cx);
        script.update(cx, |script, cx| {
            script.set_line_number(false, window, cx);
        });
        let body_error_line = Rc::new(Cell::new(json_error_line(&rule.body)));
        let broken_line = Rc::new(BrokenLine(body_error_line.clone()));
        body.update(cx, |body, cx| {
            body.create_line_decorations_collection(broken_line, cx);
        });
        let notify =
            |_: &mut DebuggerPage, _, event: &InputEvent, cx: &mut Context<DebuggerPage>| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            };
        let body_changes = cx.subscribe(&body, |page, body, event: &InputEvent, cx| {
            let Some(editor) = page
                .mocks
                .editor
                .as_mut()
                .filter(|_| matches!(event, InputEvent::Change))
            else {
                return;
            };
            let text = body.read(cx).value();
            editor.body_check = Some(cx.spawn(async move |page, cx| {
                cx.background_executor().timer(BODY_CHECK_DELAY).await;
                let line = cx
                    .background_executor()
                    .spawn(async move { json_error_line(&text) })
                    .await;
                page.update(cx, |page, cx| {
                    if let Some(editor) = page.mocks.editor.as_ref() {
                        editor.body_error_line.set(line);
                    }
                    cx.notify();
                })
                .ok();
            }));
            cx.notify();
        });
        let changes = vec![
            cx.subscribe(&url_input, notify),
            cx.subscribe(&status_input, notify),
            body_changes,
        ];
        Self {
            method: rule.method,
            headers: rule
                .headers
                .iter()
                .map(|header| header_inputs(header, window, cx))
                .collect(),
            body_error_line,
            body_mode: rule.body_mode,
            is_calling_api: rule.is_calling_api,
            script,
            test: None,
            rule,
            url_input,
            status_input,
            delay_input,
            body,
            is_expanded: false,
            is_confirming_remove: false,
            body_check: None,
            _changes: changes,
        }
    }

    fn status(&self, cx: &gpui::App) -> Option<u16> {
        self.status_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .ok()
            .filter(|&status| is_valid_status(status))
    }

    pub fn draft(&self, cx: &gpui::App) -> MockRule {
        MockRule {
            body: self.body.read(cx).value().to_string(),
            script: self.script.read(cx).value().to_string(),
            ..self.draft_head(cx)
        }
    }

    /// The draft without its body and script, which are the large part.
    fn draft_head(&self, cx: &gpui::App) -> MockRule {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let headers = self
            .headers
            .iter()
            .map(|header| MockHeader {
                name: text(&header.name),
                value: text(&header.value),
            })
            .collect();
        MockRule {
            method: self.method,
            url_part: text(&self.url_input).trim().to_owned(),
            status: self.status(cx).unwrap_or(self.rule.status),
            delay_milliseconds: text(&self.delay_input).trim().parse().unwrap_or_default(),
            headers,
            body: String::new(),
            body_mode: self.body_mode,
            script: String::new(),
            is_calling_api: self.is_calling_api,
            ..self.rule.without_bodies()
        }
    }

    fn can_save(&self, cx: &gpui::App) -> bool {
        !self.url_input.read(cx).value().trim().is_empty() && self.status(cx).is_some()
    }
}

/// Paints the row where the JSON breaks.
struct BrokenLine(Rc<Cell<Option<usize>>>);

impl LineDecorationProvider for BrokenLine {
    fn line_decorations(&self, rows: Range<usize>, cx: &gpui::App) -> Vec<LineDecoration> {
        let color = cx.palette().destructive.opacity(TINT_STRONG);
        self.0
            .get()
            .and_then(|line| line.checked_sub(1))
            .filter(|row| rows.contains(row))
            .map(|row| LineDecoration::new(row).with_background(color))
            .into_iter()
            .collect()
    }
}

fn code_editor(
    language: &'static str,
    text: &str,
    window: &mut Window,
    cx: &mut Context<DebuggerPage>,
) -> Entity<EditorState> {
    let text = text.to_owned();
    let editor = cx.new(|cx| {
        EditorState::new(window, cx)
            .language(language)
            .soft_wrap(false)
            .folding(false)
            .indent_guides(false)
    });
    editor.update(cx, |editor, cx| editor.set_value(text, window, cx));
    editor
}

fn method_label(method: MockMethod) -> String {
    match method {
        MockMethod::Any => t("debugger.mocks.anyMethod"),
        method => method.key().to_owned(),
    }
}

fn label(text: String, palette: &Palette) -> Div {
    div()
        .mb(px(0.25 * REM))
        .text_size(px(LABEL_TEXT))
        .text_color(palette.muted_foreground)
        .child(text)
}

fn tool_button(id: &'static str, icon: IconName, tooltip: String) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(Icon::new(icon).size(px(ICON_SIZE)))
        .tooltip(tooltip)
}

/// Text that acts, in the blue meant for text, as the web UI's link buttons.
fn link(id: &'static str, text: String, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .self_start()
        .cursor_pointer()
        .text_color(palette.primary_ink)
        .hover(|link| link.underline())
        .child(text)
}

pub(crate) fn editor_of(page: &mut DebuggerPage) -> Option<&mut MockEditor> {
    page.mocks.editor.as_mut()
}

impl DebuggerPage {
    /// The most recent first, as the user is most likely looking for what the page just did.
    pub(crate) fn matching_requests(&self, rule: &MockRule) -> Vec<&NetworkRequest> {
        let mut matches: Vec<&NetworkRequest> = self
            .network
            .requests
            .iter()
            .filter(|request| does_rule_match(rule, &request.method, &request.url))
            .collect();
        matches.reverse();
        matches
    }

    pub(crate) fn render_mock_editor(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let draft = editor.draft_head(cx);
        let fields = div()
            .id("mock-editor-fields")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(0.75 * REM))
            .p(px(0.125 * REM))
            .when(!editor.is_expanded, |fields| {
                fields
                    .child(self.render_url_fields(editor, palette, cx))
                    .child(self.render_matches(&draft, palette))
                    .child(render_status_fields(editor, palette, cx))
            })
            .child(self.render_body_fields(editor, palette, cx))
            .when(!editor.is_expanded, |fields| {
                fields.child(render_header_rows(editor, palette, cx))
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .on_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
                let Some(editor) = editor_of(page).filter(|editor| editor.is_expanded) else {
                    return;
                };
                if event.keystroke.key == "escape" {
                    editor.is_expanded = false;
                    cx.notify();
                }
            }))
            .child(self.render_mock_editor_header(editor, palette, cx))
            .child(fields)
            .child(self.render_mock_editor_footer(editor, palette, cx))
    }

    fn render_mock_editor_header(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_saved = self
            .mocks
            .rules
            .iter()
            .any(|kept| kept.id == editor.rule.id);
        let title: SharedString = if editor.rule.url_part.is_empty() {
            t("debugger.mocks.untitled").into()
        } else {
            editor.rule.url_part.clone().into()
        };
        let tooltip = title.clone();
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.375 * REM))
            .child(
                tool_button("mock-back", IconName::ChevronLeft, t("debugger.mocks.back"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.close_mock(cx))),
            )
            .child(
                div()
                    .id("mock-title")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(MONO_FONT)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.foreground)
                    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                    .child(title),
            )
            .child(
                tool_button(
                    "mock-duplicate",
                    IconName::Copy,
                    t("debugger.mocks.duplicate"),
                )
                .disabled(!is_saved)
                .on_click(
                    cx.listener(|page, _: &ClickEvent, window, cx| page.duplicate_mock(window, cx)),
                ),
            )
    }

    fn render_url_fields(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .flex_col()
            .child(label(t("debugger.mocks.urlPart"), palette))
            .child(
                div()
                    .flex()
                    .gap(px(0.5 * REM))
                    .child(self.render_method_select(editor.method, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(MONO_FONT)
                            .child(Input::new(&editor.url_input).small()),
                    ),
            )
            .child(
                div()
                    .mt(px(0.25 * REM))
                    .text_size(px(LABEL_TEXT))
                    .text_color(palette.muted_foreground)
                    .child(t("debugger.mocks.urlPartHint")),
            )
    }

    fn render_method_select(&self, method: MockMethod, cx: &mut Context<Self>) -> AnyElement {
        let palette = *cx.palette();
        let trigger = Button::new("mock-method")
            .outline()
            .small()
            .w(px(METHOD_WIDTH))
            .tooltip(t("debugger.mocks.method"))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_between()
                    .child(method_label(method))
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(ICON_SIZE))
                            .text_color(palette.muted_foreground),
                    ),
            );
        let page = cx.entity().downgrade();
        Popover::new("mock-method-popover")
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let rows = MockMethod::ALL.map(|option| {
                    let page = page.clone();
                    let icon = (option == method).then_some(IconName::Check);
                    menu_row(
                        ("mock-method", option as usize),
                        icon,
                        method_label(option),
                        &palette,
                    )
                    .on_click(cx.listener(
                        move |state, _: &ClickEvent, window, cx| {
                            state.dismiss(window, cx);
                            page.update(cx, |page, cx| {
                                if let Some(editor) = editor_of(page) {
                                    editor.method = option;
                                }
                                cx.notify();
                            })
                            .ok();
                        },
                    ))
                });
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(METHOD_WIDTH))
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_matches(&self, draft: &MockRule, palette: &Palette) -> Div {
        let matches = self.matching_requests(draft);
        let rows = matches
            .iter()
            .take(MAX_SHOWN_MATCHES)
            .enumerate()
            .map(|(index, request)| {
                let is_mocked = self.mocks.mocked_ids.contains(&request.request_id);
                render_match(index, request, (&draft.url_part, is_mocked), palette)
            });
        div()
            .flex()
            .flex_shrink_0()
            .flex_col()
            .overflow_hidden()
            .rounded(px(BOX_RADIUS))
            .border_1()
            .border_color(palette.border)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px(px(0.5 * REM))
                    .py(px(0.375 * REM))
                    .bg(palette.muted.opacity(TINT_EMPHASIS))
                    .text_size(px(LABEL_TEXT))
                    .text_color(palette.muted_foreground)
                    .child(t("debugger.mocks.matches"))
                    .child(matches.len().to_string()),
            )
            .when(matches.is_empty(), |list| {
                list.child(
                    div()
                        .px(px(0.5 * REM))
                        .py(px(0.375 * REM))
                        .border_t_1()
                        .border_color(palette.border)
                        .text_color(palette.muted_foreground)
                        .child(t("debugger.mocks.noMatches")),
                )
            })
            .children(rows)
    }

    fn render_body_fields(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let area = div()
            .flex()
            .flex_col()
            .gap(px(0.375 * REM))
            .map(|area| {
                if editor.is_expanded {
                    area.flex_1().min_h_0()
                } else {
                    area.flex_shrink_0()
                }
            })
            .child(render_body_bar(editor, palette, cx));
        if editor.body_mode == BodyMode::Javascript {
            return area.child(self.render_script_fields(editor, palette, cx));
        }
        let body = Editor::new(&editor.body)
            .rounded(px(CONTROL_RADIUS))
            .border_color(palette.border)
            .bg(palette.muted.opacity(TINT_EMPHASIS))
            .font_family(MONO_FONT)
            .text_size(px(LABEL_TEXT));
        area.child(
            link(
                "mock-real-response",
                t("debugger.mocks.useRealResponse"),
                palette,
            )
            .on_click(
                cx.listener(|page, _: &ClickEvent, window, cx| page.use_real_response(window, cx)),
            ),
        )
        .child(if editor.is_expanded {
            body.flex_1().min_h_0()
        } else {
            body.h(px(BODY_HEIGHT))
        })
        .children(editor.body_error_line.get().map(|line| {
            div()
                .text_size(px(LABEL_TEXT))
                .text_color(palette.destructive)
                .child(t_with(
                    "debugger.mocks.invalidJson",
                    &[("line", Param::Number(line as i64))],
                ))
        }))
    }

    /// Removing asks once more in place, and the question takes the whole footer while it is asked.
    fn render_mock_editor_footer(
        &self,
        editor: &MockEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_saved = self
            .mocks
            .rules
            .iter()
            .any(|kept| kept.id == editor.rule.id);
        let footer = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .pt(px(0.5 * REM))
            .border_t_1()
            .border_color(palette.border);
        if is_saved && editor.is_confirming_remove {
            return footer.children(render_remove_question(&editor.rule.id, cx));
        }
        footer
            .when(is_saved, |footer| {
                footer.child(
                    tool_button("mock-remove", IconName::Trash, t("debugger.mocks.remove"))
                        .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                            if let Some(editor) = editor_of(page) {
                                editor.is_confirming_remove = true;
                            }
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("mock-cancel")
                    .outline()
                    .small()
                    .ml_auto()
                    .label(t("debugger.mocks.cancel"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.close_mock(cx))),
            )
            .child(
                Button::new("mock-save")
                    .primary()
                    .small()
                    .label(t("debugger.mocks.save"))
                    .disabled(!editor.can_save(cx))
                    .on_click(
                        cx.listener(|page, _: &ClickEvent, window, cx| page.save_mock(window, cx)),
                    ),
            )
    }
}

fn render_remove_question(id: &str, cx: &mut Context<DebuggerPage>) -> [Button; 2] {
    let id = id.to_owned();
    [
        Button::new("mock-confirm-remove")
            .danger()
            .small()
            .icon(Icon::new(IconName::Trash).size(px(ICON_SIZE)))
            .label(t("debugger.mocks.confirmRemove"))
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| page.remove_mock(&id, cx))),
        Button::new("mock-keep")
            .ghost()
            .small()
            .label(t("debugger.mocks.keep"))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                if let Some(editor) = editor_of(page) {
                    editor.is_confirming_remove = false;
                }
                cx.notify();
            })),
    ]
}

fn render_match(
    index: usize,
    request: &NetworkRequest,
    (part, is_mocked): (&str, bool),
    palette: &Palette,
) -> AnyElement {
    let url: SharedString = request.url.clone().into();
    let highlights: Vec<_> = part_range(&request.url, part)
        .into_iter()
        .map(|range| (range, match_style(palette.match_hit)))
        .collect();
    let tooltip = url.clone();
    div()
        .id(("mock-match", index))
        .flex()
        .gap(px(0.5 * REM))
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .border_t_1()
        .border_color(palette.border)
        .font_family(MONO_FONT)
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            div()
                .flex_shrink_0()
                .w(px(MATCH_METHOD_WIDTH))
                .text_color(palette.muted_foreground)
                .child(request.method.clone()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .child(StyledText::new(url).with_highlights(highlights)),
                )
                .when(is_mocked, |cell| {
                    cell.child(
                        div()
                            .text_color(palette.edited)
                            .child(t("debugger.network.mocked")),
                    )
                }),
        )
        .into_any_element()
}

fn render_status_fields(
    editor: &MockEditor,
    palette: &Palette,
    cx: &mut Context<DebuggerPage>,
) -> Div {
    let is_status_valid = editor.status(cx).is_some();
    let column = |title: String, input: &Entity<InputState>| {
        div()
            .flex()
            .flex_shrink_0()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(label(title, palette))
            .child(
                div()
                    .font_family(MONO_FONT)
                    .child(Input::new(input).small()),
            )
    };
    div()
        .flex()
        .gap(px(0.5 * REM))
        .child(
            column(t("debugger.mocks.status"), &editor.status_input).when(
                !is_status_valid,
                |column| {
                    column.child(
                        div()
                            .mt(px(0.25 * REM))
                            .text_size(px(LABEL_TEXT))
                            .text_color(palette.destructive)
                            .child(t("debugger.mocks.invalidStatus")),
                    )
                },
            ),
        )
        .child(column(t("debugger.mocks.delayLabel"), &editor.delay_input))
}

fn render_body_bar(editor: &MockEditor, palette: &Palette, cx: &mut Context<DebuggerPage>) -> Div {
    let expand_key = if editor.is_expanded {
        "debugger.mocks.collapse"
    } else {
        "debugger.mocks.expand"
    };
    let expand_icon = if editor.is_expanded {
        IconName::Minimize2
    } else {
        IconName::Maximize2
    };
    div()
        .flex()
        .items_center()
        .gap(px(0.5 * REM))
        .child(
            div()
                .text_size(px(LABEL_TEXT))
                .text_color(palette.muted_foreground)
                .child(t("debugger.mocks.body")),
        )
        .child(
            div()
                .flex()
                .child(mode_button(BodyMode::Json, editor.body_mode, cx).rounded_r_none())
                .child(
                    mode_button(BodyMode::Javascript, editor.body_mode, cx)
                        .rounded_l_none()
                        .border_l_0(),
                ),
        )
        .child(
            div()
                .flex()
                .ml_auto()
                .gap(px(0.125 * REM))
                .children(match editor.body_mode {
                    BodyMode::Json => json_tools(editor, cx),
                    BodyMode::Javascript => script_tools(cx),
                })
                .child(
                    tool_button("mock-expand", expand_icon, t(expand_key)).on_click(cx.listener(
                        |page, _: &ClickEvent, _, cx| {
                            if let Some(editor) = editor_of(page) {
                                editor.is_expanded = !editor.is_expanded;
                            }
                            cx.notify();
                        },
                    )),
                ),
        )
}

fn mode_button(mode: BodyMode, current: BodyMode, cx: &mut Context<DebuggerPage>) -> Button {
    let (id, key) = match mode {
        BodyMode::Json => ("mock-mode-json", "debugger.mocks.bodyModes.json"),
        BodyMode::Javascript => (
            "mock-mode-javascript",
            "debugger.mocks.bodyModes.javascript",
        ),
    };
    Button::new(id)
        .outline()
        .xsmall()
        .selected(mode == current)
        .label(t(key))
        .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
            if let Some(editor) = editor_of(page) {
                editor.body_mode = mode;
            }
            cx.notify();
        }))
}

fn json_tools(editor: &MockEditor, cx: &mut Context<DebuggerPage>) -> [Button; 2] {
    let body = editor.body.read(cx).value();
    let can_format = !body.trim().is_empty() && editor.body_error_line.get().is_none();
    [
        tool_button("mock-format", IconName::Braces, t("debugger.mocks.format"))
            .disabled(!can_format)
            .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                let Some(editor) = editor_of(page) else {
                    return;
                };
                let text = pretty_body(&editor.body.read(cx).value()).0;
                editor
                    .body
                    .update(cx, |body, cx| body.set_value(text, window, cx));
            })),
        tool_button("mock-clear", IconName::Trash, t("debugger.mocks.clear")).on_click(
            cx.listener(|page, _: &ClickEvent, window, cx| {
                if let Some(editor) = editor_of(page) {
                    editor
                        .body
                        .update(cx, |body, cx| body.set_value("", window, cx));
                }
            }),
        ),
    ]
}

fn script_tools(cx: &mut Context<DebuggerPage>) -> [Button; 2] {
    [
        tool_button("mock-test", IconName::Play, t("debugger.mocks.test.action")).on_click(
            cx.listener(|page, _: &ClickEvent, window, cx| page.test_mock_script(window, cx)),
        ),
        tool_button(
            "mock-restore-template",
            IconName::RotateCcw,
            t("debugger.mocks.restoreTemplate"),
        )
        .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
            if let Some(editor) = editor_of(page) {
                editor.script.update(cx, |script, cx| {
                    script.set_value(SCRIPT_TEMPLATE, window, cx)
                });
            }
        })),
    ]
}

fn render_header_rows(
    editor: &MockEditor,
    palette: &Palette,
    cx: &mut Context<DebuggerPage>,
) -> Div {
    let rows = editor.headers.iter().enumerate().map(|(index, header)| {
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(0.25 * REM))
            .font_family(MONO_FONT)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&header.name).small()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&header.value).small()),
            )
            .child(
                Button::new(("mock-remove-header", index))
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::X).size(px(ICON_SIZE)))
                    .tooltip(t("debugger.mocks.removeHeader"))
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        if let Some(editor) = editor_of(page) {
                            editor.headers.remove(index);
                        }
                        cx.notify();
                    })),
            )
    });
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(0.25 * REM))
                .text_size(px(LABEL_TEXT))
                .text_color(palette.muted_foreground)
                .child(t("debugger.mocks.headers"))
                .child(
                    link("mock-add-header", t("debugger.mocks.addHeader"), palette).on_click(
                        cx.listener(|page, _: &ClickEvent, window, cx| {
                            let empty = MockHeader {
                                name: String::new(),
                                value: String::new(),
                            };
                            let inputs = header_inputs(&empty, window, cx);
                            if let Some(editor) = editor_of(page) {
                                editor.headers.push(inputs);
                            }
                            cx.notify();
                        }),
                    ),
                ),
        )
        .child(div().flex().flex_col().gap(px(0.25 * REM)).children(rows))
}
