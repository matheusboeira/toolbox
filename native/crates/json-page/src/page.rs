use std::{collections::HashSet, ops::Range, time::Duration};

use gpui::{
    App, AppContext as _, ClickEvent, ClipboardItem, Context, Div, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled, Subscription, Task, Window, div,
    prelude::FluentBuilder as _, px, radians, uniform_list,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Editor, EditorState, InputEvent},
    notification::Notification,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use serde_json::Value;
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, REM, TINT_EMPHASIS};

use crate::{
    parse::{Parsed, minified, parse, pretty},
    rows::{JsonKey, JsonPath, ROOT_ID, container_ids, json_rows, path_id, path_text},
};

const PANEL_GAP: f32 = REM;
const SECTION_GAP: f32 = 0.375 * REM;
const PANEL_HEADER_HEIGHT: f32 = 1.75 * REM;
const TOOL_BUTTON_SIZE: f32 = 1.5 * REM;
const TOOL_ICON_SIZE: f32 = 0.75 * REM;
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_XS_LINE: f32 = REM;
const TEXT_SM: f32 = 0.875 * REM;
const PANEL_RADIUS: f32 = 0.625 * REM;
const TREE_INDENT: f32 = REM;
const TREE_ROW_PADDING: f32 = 0.5 * REM;
const TREE_CHEVRON_SIZE: f32 = 0.875 * REM;
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;
/// The pause in typing before the text is parsed, so a large document is not parsed on every key.
const PARSE_DELAY: Duration = Duration::from_millis(250);

/// One visible line of the tree, its texts built once, so scrolling only draws.
struct TreeRow {
    id: String,
    path: JsonPath,
    is_container: bool,
    is_open: bool,
    key: SharedString,
    preview: SharedString,
}

/// The pasted text lives as long as the window: nothing is saved.
pub struct JsonPage {
    editor: Entity<EditorState>,
    parsed: Parsed,
    open_ids: HashSet<String>,
    selected: JsonPath,
    rows: Vec<TreeRow>,
    is_empty: bool,
    line_count: usize,
    parsing: Option<Task<()>>,
    _editor_changes: Subscription,
}

impl JsonPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .soft_wrap(false)
                .folding(false)
                .indent_guides(false)
        });
        let editor_changes = cx.subscribe(&editor, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.text_changed(cx);
            }
        });

        Self {
            editor,
            parsed: Parsed::Empty,
            open_ids: HashSet::from([ROOT_ID.to_owned()]),
            selected: Vec::new(),
            rows: Vec::new(),
            is_empty: true,
            line_count: 0,
            parsing: None,
            _editor_changes: editor_changes,
        }
    }

    fn text(&self, cx: &App) -> SharedString {
        self.editor.read(cx).value()
    }

    fn value(&self) -> Option<&Value> {
        match &self.parsed {
            Parsed::Valid(value) => Some(value),
            _ => None,
        }
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.is_empty = text.is_empty();
        self.line_count = text.split('\n').count();
        self.parsing = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(PARSE_DELAY).await;
            let parsed = cx
                .background_executor()
                .spawn(async move { parse(&text) })
                .await;
            page.update(cx, |page, cx| {
                page.parsed = parsed;
                page.refresh_rows();
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.set_value(text, window, cx));
        self.text_changed(cx);
    }

    fn refresh_rows(&mut self) {
        let Some(value) = self.value() else {
            self.rows.clear();
            return;
        };
        self.rows = json_rows(value, &self.open_ids)
            .into_iter()
            .map(|row| TreeRow {
                key: key_label(&row.path).into(),
                preview: preview_text(row.value, row.child_count).into(),
                is_container: row.child_count.is_some(),
                is_open: row.is_open,
                id: row.id,
                path: row.path,
            })
            .collect();
    }

    fn set_open_ids(&mut self, open_ids: HashSet<String>, cx: &mut Context<Self>) {
        self.open_ids = open_ids;
        self.refresh_rows();
        cx.notify();
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        self.selected = row.path.clone();
        if !row.is_container {
            cx.notify();
            return;
        }

        let id = row.id.clone();
        if !self.open_ids.remove(&id) {
            self.open_ids.insert(id);
        }
        self.refresh_rows();
        cx.notify();
    }

    fn format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.value().map(pretty) else {
            return;
        };
        self.set_text(text, window, cx);
    }

    fn minify(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.value().map(minified) else {
            return;
        };
        self.set_text(text, window, cx);
    }

    fn copy_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(path_text(&self.selected)));
        window.push_notification(Notification::success(t("debugger.network.copied")), cx);
    }

    fn expand_all(&mut self, cx: &mut Context<Self>) {
        let Some(ids) = self.value().map(container_ids) else {
            return;
        };
        self.set_open_ids(ids.into_iter().collect(), cx);
    }

    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.set_open_ids(HashSet::from([ROOT_ID.to_owned()]), cx);
    }

    fn render_editor_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_value = self.value().is_some();
        let is_empty = self.is_empty;
        let palette = *cx.palette();
        let tools = tool_bar()
            .child(
                tool_button("format", IconName::Braces, t("json.format"), !has_value).on_click(
                    cx.listener(|page, _: &ClickEvent, window, cx| page.format(window, cx)),
                ),
            )
            .child(
                tool_button("minify", IconName::Minimize, t("json.minify"), !has_value).on_click(
                    cx.listener(|page, _: &ClickEvent, window, cx| page.minify(window, cx)),
                ),
            )
            .child(
                tool_button("clear", IconName::Trash, t("json.clear"), is_empty).on_click(
                    cx.listener(|page, _: &ClickEvent, window, cx| {
                        page.set_text(String::new(), window, cx)
                    }),
                ),
            );

        section()
            .child(
                panel_header(cx)
                    .child(div().truncate().child(t("json.editor")))
                    .child(tools),
            )
            .child(
                Editor::new(&self.editor)
                    .flex_1()
                    .min_h_0()
                    .rounded(px(PANEL_RADIUS))
                    .border_color(palette.border)
                    .bg(palette.muted.opacity(TINT_EMPHASIS))
                    .font_family(MONO_FONT)
                    .text_size(px(TEXT_XS)),
            )
            .child(self.render_status(cx))
    }

    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette();
        let (message, color) = match &self.parsed {
            Parsed::Invalid { line } => (
                t_with("json.invalid", &[("line", (*line).into())]),
                palette.destructive,
            ),
            Parsed::Empty => (t("json.paste"), palette.muted_foreground),
            Parsed::Valid(_) => {
                let count = self.line_count;
                (
                    t_with("json.valid", &[("count", count.into())]),
                    palette.muted_foreground,
                )
            }
        };

        div()
            .text_size(px(TEXT_XS))
            .line_height(px(TEXT_XS_LINE))
            .text_color(color)
            .child(message)
    }

    fn render_tree_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_value = self.value().is_some();
        let path: SharedString = path_text(&self.selected).into();
        let palette = *cx.palette();
        let path_label = div()
            .id("selected-path")
            .truncate()
            .font_family(MONO_FONT)
            .tooltip({
                let path = path.clone();
                move |window, cx| Tooltip::new(path.clone()).build(window, cx)
            })
            .child(path);
        let tools = tool_bar()
            .child(
                tool_button(
                    "copy-path",
                    IconName::Copy,
                    t("json.tree.copyPath"),
                    !has_value,
                )
                .on_click(
                    cx.listener(|page, _: &ClickEvent, window, cx| page.copy_path(window, cx)),
                ),
            )
            .child(
                tool_button(
                    "expand-all",
                    IconName::ChevronsUpDown,
                    t("json.tree.expandAll"),
                    !has_value,
                )
                .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.expand_all(cx))),
            )
            .child(
                tool_button(
                    "collapse-all",
                    IconName::ChevronsDownUp,
                    t("json.tree.collapseAll"),
                    !has_value,
                )
                .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.collapse_all(cx))),
            );
        let panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(PANEL_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.card);
        let content = if has_value {
            self.render_tree(cx).into_any_element()
        } else {
            empty_tree(palette.muted_foreground).into_any_element()
        };

        section()
            .child(panel_header(cx).child(path_label).child(tools))
            .child(panel.child(content))
    }

    fn render_tree(&self, cx: &mut Context<Self>) -> impl IntoElement {
        uniform_list(
            "json-tree",
            self.rows.len(),
            cx.processor(|page, range: Range<usize>, _window, cx| {
                range
                    .map(|index| page.render_row(index, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .flex_1()
        .py(px(0.25 * REM))
        .font_family(MONO_FONT)
        .text_size(px(TEXT_XS))
        .line_height(px(TEXT_XS_LINE))
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = *cx.palette();
        let row = &self.rows[index];
        let is_selected = path_id(&self.selected) == row.id;
        let depth = row.path.len() as f32;
        let chevron = Icon::new(IconName::ChevronRight)
            .size(px(TREE_CHEVRON_SIZE))
            .flex_shrink_0()
            .text_color(palette.muted_foreground)
            .when(row.is_open, |icon| icon.rotate(radians(QUARTER_TURN)))
            .when(!row.is_container, |icon| icon.invisible());

        div()
            .id(index)
            .text_size(px(TEXT_XS))
            .line_height(px(TEXT_XS_LINE))
            .flex()
            .items_center()
            .gap(px(0.25 * REM))
            .w_full()
            .py(px(0.125 * REM))
            .pr(px(TREE_ROW_PADDING))
            .pl(px(depth * TREE_INDENT + TREE_ROW_PADDING))
            .map(|element| {
                if is_selected {
                    element.bg(palette.selected)
                } else {
                    element.hover(|element| element.bg(palette.accent))
                }
            })
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| page.pick(index, cx)))
            .child(chevron)
            .child(key_element(row, palette.muted_foreground))
            .child(
                div()
                    .truncate()
                    .text_color(palette.muted_foreground)
                    .child(row.preview.clone()),
            )
    }
}

impl Render for JsonPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .min_h_0()
            .gap(px(PANEL_GAP))
            .child(self.render_editor_section(cx))
            .child(self.render_tree_section(cx))
    }
}

fn section() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .gap(px(SECTION_GAP))
}

fn panel_header(cx: &App) -> Div {
    div()
        .flex()
        .h(px(PANEL_HEADER_HEIGHT))
        .items_center()
        .gap(px(0.5 * REM))
        .text_size(px(TEXT_XS))
        .line_height(px(TEXT_XS_LINE))
        .text_color(cx.palette().muted_foreground)
}

fn tool_bar() -> Div {
    div().ml_auto().flex().gap(px(0.125 * REM))
}

fn tool_button(id: &'static str, icon: IconName, label: String, is_disabled: bool) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .size(px(TOOL_BUTTON_SIZE))
        .icon(Icon::new(icon).size(px(TOOL_ICON_SIZE)))
        .tooltip(label)
        .disabled(is_disabled)
}

fn empty_tree(color: Hsla) -> impl IntoElement {
    div()
        .m_auto()
        .px(px(REM))
        .text_center()
        .text_size(px(TEXT_SM))
        .text_color(color)
        .child(t("json.tree.empty"))
}

fn key_element(row: &TreeRow, root_color: Hsla) -> Div {
    let element = div().flex_shrink_0().child(row.key.clone());
    if row.path.is_empty() {
        element.text_color(root_color)
    } else {
        element.font_weight(FontWeight::MEDIUM)
    }
}

fn key_label(path: &[JsonKey]) -> String {
    match path.last() {
        None => "$".to_owned(),
        Some(JsonKey::Index(index)) => format!("[{index}]"),
        Some(JsonKey::Name(name)) => name.clone(),
    }
}

fn preview_text(value: &Value, child_count: Option<usize>) -> String {
    let Some(count) = child_count else {
        return value.to_string();
    };
    let key = if value.is_array() {
        "json.tree.items"
    } else {
        "json.tree.keys"
    };

    t_with(key, &[("count", count.into())])
}
