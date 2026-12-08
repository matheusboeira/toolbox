use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FollowMode,
    InteractiveElement as _, IntoElement, KeyDownEvent, ListAlignment, ListState,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, list, prelude::FluentBuilder as _, px,
};
use gpui_base::SelectableText;
use gpui_component::{
    Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use serde_json::{Value, json};
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TEXT_SM, TEXT_XS, TINT_LIGHT};

use crate::urls::file_name;
use crate::{
    console_entries::{
        LevelGroup, LogEntry, LogLevel, LogPlace, add_entries, entry_of, history_step,
        is_log_shown, value_text, with_command,
    },
    edit_value::exception_message,
    page::DebuggerPage,
    protocol::Reply,
    scripts::SourceLine,
    target_menu::{MENU_GAP, menu_row},
};

const LIST_OVERDRAW: f32 = 10. * REM;
const LEVEL_MENU_WIDTH: f32 = 10. * REM;
const ENTRY_ICON_SIZE: f32 = 0.875 * REM;
const PLACE_MAX_WIDTH: f32 = 8. * REM;
const FIELD_HEIGHT: f32 = 1.75 * REM;

/// The page's console and the browser's own messages, with the commands run from the panel and what they gave back.
pub struct Console {
    pub entries: Vec<Rc<LogEntry>>,
    next_id: u64,
    history: Vec<String>,
    history_position: Option<usize>,
    groups: Vec<LevelGroup>,
    list: ListState,
    filter_input: Entity<InputState>,
    command_input: Entity<InputState>,
    _subscriptions: [Subscription; 2],
}

impl Console {
    pub fn new(window: &mut Window, cx: &mut Context<DebuggerPage>) -> Self {
        let filter_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.console.filter")));
        let command_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.console.run")));
        let subscriptions = [
            cx.subscribe_in(&filter_input, window, DebuggerPage::console_filter_changed),
            cx.subscribe_in(
                &command_input,
                window,
                DebuggerPage::console_command_changed,
            ),
        ];
        let list = ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW));
        list.set_follow_mode(FollowMode::Tail);
        Self {
            entries: Vec::new(),
            next_id: 0,
            history: Vec::new(),
            history_position: None,
            groups: LevelGroup::ALL.to_vec(),
            list,
            filter_input,
            command_input,
            _subscriptions: subscriptions,
        }
    }

    pub fn error_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.level == LogLevel::Error)
            .count()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.list.reset(0);
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

impl DebuggerPage {
    fn console_filter(&self, cx: &App) -> String {
        self.console.filter_input.read(cx).value().to_string()
    }

    fn shown_logs(&self, cx: &App) -> Vec<Rc<LogEntry>> {
        let filter = self.console_filter(cx);
        self.console
            .entries
            .iter()
            .filter(|entry| is_log_shown(entry, &filter, &self.console.groups))
            .cloned()
            .collect()
    }

    fn reset_console_list(&mut self, cx: &mut Context<Self>) {
        let count = self.shown_logs(cx).len();
        self.console.list.reset(count);
        cx.notify();
    }

    fn push_logs(&mut self, added: Vec<LogEntry>, cx: &mut Context<Self>) {
        let filter = self.console_filter(cx);
        let shown_count = added
            .iter()
            .filter(|entry| is_log_shown(entry, &filter, &self.console.groups))
            .count();
        let dropped_shown = add_entries(&mut self.console.entries, added)
            .iter()
            .filter(|entry| is_log_shown(entry, &filter, &self.console.groups))
            .count();
        // Spliced rather than reset, which would lose the scroll position.
        self.console.list.splice(0..dropped_shown, 0);
        let count = self.console.list.item_count();
        self.console.list.splice(count..count, shown_count);
        cx.notify();
    }

    /// Tells whether the event was a console one.
    pub(crate) fn receive_console(
        &mut self,
        method: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> bool {
        let id = self.console.next_id + 1;
        let Some(entry) = entry_of(method, params, id) else {
            return false;
        };
        self.console.take_id();
        self.push_logs(vec![entry], cx);
        true
    }

    fn note(&mut self, level: LogLevel, text: String, cx: &mut Context<Self>) {
        let id = self.console.take_id();
        let entry = LogEntry {
            id,
            level,
            text,
            place: None,
        };
        self.push_logs(vec![entry], cx);
    }

    /// Paused, the code runs in the selected frame, where its variables are; otherwise in the page, as typed into
    /// the browser's console.
    fn run_command(&mut self, text: &str, cx: &mut Context<Self>) {
        self.note(LogLevel::Command, text.to_owned(), cx);
        self.console.history = with_command(&self.console.history, text);
        self.console.history_position = None;
        let mut params = json!({
            "expression": text,
            "includeCommandLineAPI": true,
            "generatePreview": true,
        });
        let method = match self.selected_frame() {
            Some(frame) => {
                params["callFrameId"] = json!(frame.call_frame_id);
                "Debugger.evaluateOnCallFrame"
            }
            None => {
                params["replMode"] = json!(true);
                params["awaitPromise"] = json!(true);
                params["userGesture"] = json!(true);
                "Runtime.evaluate"
            }
        };
        self.call_in_tab(Reply::Command, method, params);
    }

    pub(crate) fn command_answered(&mut self, result: &Value, cx: &mut Context<Self>) {
        match exception_message(result) {
            Some(message) => self.note(LogLevel::Error, message, cx),
            None => self.note(LogLevel::Result, value_text(&result["result"]), cx),
        }
    }

    pub(crate) fn command_refused(&mut self, message: &str, cx: &mut Context<Self>) {
        self.note(LogLevel::Error, message.to_owned(), cx);
    }

    pub(crate) fn update_command_placeholder(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = t(if self.is_paused() {
            "debugger.console.runPaused"
        } else {
            "debugger.console.run"
        });
        self.console.command_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
        });
    }

    fn console_filter_changed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::Change) {
            self.reset_console_list(cx);
        }
    }

    fn console_command_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { .. }) {
            return;
        }
        let text = input.read(cx).value().to_string();
        if text.trim().is_empty() || self.tab_id.is_none() {
            return;
        }
        self.run_command(&text, cx);
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }

    /// The arrows walk back through what was run before; past the newest command the line is empty.
    fn step_history(&mut self, is_back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let history = &self.console.history;
        let position = history_step(self.console.history_position, history.len(), is_back);
        let text = position
            .and_then(|index| history.get(index))
            .cloned()
            .unwrap_or_default();
        self.console.history_position = position;
        self.console.command_input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
        });
    }

    fn toggle_level_group(&mut self, group: LevelGroup, cx: &mut Context<Self>) {
        let groups = &mut self.console.groups;
        match groups.iter().position(|known| *known == group) {
            Some(index) => {
                groups.remove(index);
            }
            None => groups.push(group),
        }
        self.reset_console_list(cx);
    }

    pub(crate) fn clear_console(&mut self, cx: &mut Context<Self>) {
        self.console.clear();
        cx.notify();
    }

    /// The original line a message came from, when that file is one of the listed sources.
    fn log_source(&self, place: &LogPlace) -> Option<SourceLine> {
        let script = place
            .script_id
            .as_ref()
            .and_then(|script_id| self.scripts.get(script_id));
        let located = match script {
            Some(script) => script.source_line(place.line, place.column),
            None => SourceLine {
                source_url: place.url.clone(),
                line: place.line,
            },
        };
        self.sources
            .contains_key(&located.source_url)
            .then_some(located)
    }

    pub(crate) fn render_console(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let shown = self.shown_logs(cx);
        let body = if shown.is_empty() {
            let key = if self.console.entries.is_empty() {
                "debugger.console.empty"
            } else {
                "debugger.console.noMatch"
            };
            div()
                .flex_1()
                .p(px(0.5 * REM))
                .text_color(palette.muted_foreground)
                .child(t(key))
                .into_any_element()
        } else {
            self.render_log_list(Rc::new(shown), cx)
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .p(px(0.5 * REM))
            .text_size(px(TEXT_XS))
            .child(self.render_console_bar(palette, cx))
            .child(body)
            .child(self.render_command_line(palette, cx))
    }

    fn render_console_bar(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let shown = self.shown_logs(cx).len();
        let summary = t_with(
            "debugger.console.summary",
            &[
                ("shown", Param::Number(shown as i64)),
                ("total", Param::Number(self.console.entries.len() as i64)),
            ],
        );
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.console.filter_input)
                        .small()
                        .cleanable(true),
                ),
            )
            .child(self.render_level_menu(cx))
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(palette.muted_foreground)
                    .child(summary),
            )
            .child(
                Button::new("clear-console")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Ban))
                    .tooltip(t("debugger.console.clear"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.clear_console(cx))),
            )
    }

    /// The count shows only while the menu hides something, so a narrowed list never looks complete. The menu stays
    /// open while levels are picked.
    fn render_level_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let groups = self.console.groups.clone();
        let is_narrowed = groups.len() < LevelGroup::ALL.len();
        let label = t("debugger.console.levels");
        let trigger = Button::new("log-levels")
            .outline()
            .small()
            .icon(Icon::new(IconName::ListFilter))
            .when(is_narrowed, |button| button.label(groups.len().to_string()))
            .selected(is_narrowed)
            .tooltip(label.clone());
        let page = cx.entity().downgrade();
        Popover::new("log-levels-popover")
            .anchor(Anchor::TopRight)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let rows = LevelGroup::ALL.into_iter().map(|group| {
                    let page = page.clone();
                    let icon = groups.contains(&group).then_some(IconName::Check);
                    let text = t(&format!("debugger.console.{}", group.key()));
                    menu_row(("log-level", group as usize), icon, text, &palette).on_click(
                        move |_, _, cx| {
                            page.update(cx, |page, cx| page.toggle_level_group(group, cx))
                                .ok();
                        },
                    )
                });
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(LEVEL_MENU_WIDTH))
                    .text_size(px(TEXT_SM))
                    .child(
                        div()
                            .px(px(0.5 * REM))
                            .py(px(0.25 * REM))
                            .text_size(px(TEXT_XS))
                            .text_color(palette.muted_foreground)
                            .child(label.clone()),
                    )
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    /// Follows new messages at the end until the user scrolls up to read.
    fn render_log_list(&self, shown: Rc<Vec<Rc<LogEntry>>>, cx: &mut Context<Self>) -> AnyElement {
        let page = cx.entity().downgrade();
        list(
            self.console.list.clone(),
            move |index, _, app| match shown.get(index) {
                Some(entry) => render_log_entry(entry, &page, app),
                None => div().into_any_element(),
            },
        )
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_command_line(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.25 * REM))
            .h(px(FIELD_HEIGHT))
            .font_family(MONO_FONT)
            .capture_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                let is_back = match event.keystroke.key.as_str() {
                    "up" => true,
                    "down" => false,
                    _ => return,
                };
                cx.stop_propagation();
                page.step_history(is_back, window, cx);
            }))
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(px(ENTRY_ICON_SIZE))
                    .text_color(palette.primary_ink),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.console.command_input)
                        .small()
                        .disabled(self.tab_id.is_none()),
                ),
            )
    }
}

fn level_icon(level: LogLevel, palette: &Palette) -> Option<Icon> {
    let (name, color) = match level {
        LogLevel::Error => (IconName::CircleX, palette.destructive),
        LogLevel::Warning => (IconName::TriangleAlert, palette.warning),
        LogLevel::Info => (IconName::Info, palette.muted_foreground),
        LogLevel::Command => (IconName::ChevronRight, palette.primary_ink),
        LogLevel::Result => (IconName::ChevronLeft, palette.muted_foreground),
        LogLevel::Log | LogLevel::Debug => return None,
    };
    Some(Icon::new(name).size(px(ENTRY_ICON_SIZE)).text_color(color))
}

fn level_style(row: Div, level: LogLevel, palette: &Palette) -> Div {
    match level {
        LogLevel::Error => row
            .bg(palette.destructive.opacity(TINT_LIGHT))
            .text_color(palette.destructive),
        LogLevel::Warning => row.bg(palette.warning.opacity(TINT_LIGHT)),
        LogLevel::Debug => row.text_color(palette.muted_foreground),
        LogLevel::Command => row.text_color(palette.primary_ink),
        LogLevel::Info | LogLevel::Log | LogLevel::Result => row,
    }
}

fn render_log_entry(
    entry: &LogEntry,
    page: &WeakEntity<DebuggerPage>,
    app: &mut App,
) -> AnyElement {
    let palette = *app.palette();
    let source = entry.place.as_ref().and_then(|place| {
        let page = page.upgrade()?;
        page.read(app).log_source(place)
    });
    let row = div()
        .flex()
        .w_full()
        .items_start()
        .gap(px(0.375 * REM))
        .px(px(0.5 * REM))
        .py(px(0.25 * REM))
        .border_b_1()
        .border_color(palette.border)
        .font_family(MONO_FONT)
        .text_size(px(TEXT_XS));
    level_style(row, entry.level, &palette)
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .w(px(ENTRY_ICON_SIZE))
                .h(px(REM))
                .children(level_icon(entry.level, &palette)),
        )
        .child(div().flex_1().min_w_0().child(
            SelectableText::new(("log", entry.id), entry.text.clone()).document_order(entry.id),
        ))
        .children(render_entry_place(entry, source, page, &palette))
        .into_any_element()
}

/// A file the page lists opens at its line; any other place only says where the message came from.
fn render_entry_place(
    entry: &LogEntry,
    source: Option<SourceLine>,
    page: &WeakEntity<DebuggerPage>,
    palette: &Palette,
) -> Option<AnyElement> {
    let place = entry.place.as_ref().filter(|place| !place.url.is_empty())?;
    let text = div()
        .flex_shrink_0()
        .max_w(px(PLACE_MAX_WIDTH))
        .truncate()
        .text_color(palette.muted_foreground);
    let Some(source) = source else {
        let url: SharedString = place.url.clone().into();
        return Some(
            text.id(("log-place", entry.id))
                .tooltip(move |window, cx| Tooltip::new(url.clone()).build(window, cx))
                .child(file_name(&place.url))
                .into_any_element(),
        );
    };
    let line = source.line + 1;
    let label = format!("{}:{line}", file_name(&source.source_url));
    let title: SharedString = t_with(
        "debugger.console.openSource",
        &[
            ("file", Param::Text(&source.source_url)),
            ("line", Param::Number(i64::from(line))),
        ],
    )
    .into();
    let page = page.clone();
    let hover = palette.foreground;
    Some(
        text.id(("log-place", entry.id))
            .cursor_pointer()
            .hover(move |text| text.text_color(hover))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .on_click(move |_, _, cx| {
                page.update(cx, |page, cx| {
                    page.open_source(&source.source_url, Some(source.line), cx)
                })
                .ok();
            })
            .child(label)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_file_by_its_last_path_part() {
        assert_eq!(
            file_name("http://localhost:5173/src/App.tsx?t=1"),
            "App.tsx"
        );
        assert_eq!(file_name("http://localhost:5173/"), "/");
    }
}
