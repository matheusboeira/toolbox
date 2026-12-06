use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    relative,
};
use gpui_component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM};

use crate::files::chevron;
use crate::{
    column_widths::ColumnSide,
    edit_value::{ValueEditing, initial_edit_text, is_editable_scope},
    files::{TEXT_XS, panel_card},
    inspect::scope_path,
    page::{DebuggerPage, Frame},
    side_tabs::SideTab,
    urls::is_library_source,
    variables::{Owner, RowParent, Variable, VariableRow, variable_rows},
};

const ROW_RADIUS: f32 = 0.375 * REM;
const SMALL_ICON_SIZE: f32 = 0.75 * REM;
const NESTING_INDENT: f32 = 0.75 * REM;
/// A long name leaves the rest of the row to its value.
const NAME_MAX_SHARE: f32 = 0.6;
const SCOPE_KINDS: [&str; 8] = [
    "local", "closure", "block", "script", "catch", "with", "module", "eval",
];
const WATCH_PATH: &str = "watch";
/// Past this, a scope stops drawing rows: each is a plain element, built every frame.
const MAX_SHOWN_VARIABLE_ROWS: usize = 500;
const RUNNING_INSPECTION_SHARE: f32 = 0.5;
const PAUSED_BREAKPOINTS_SHARE: f32 = 0.3;
const BREAKPOINTS_MIN_HEIGHT: f32 = 5. * REM;
const ACTION_ICON_SIZE: f32 = 0.875 * REM;

/// A foldable section's title row; its open or closed state is kept by `id`.
pub(crate) struct Heading<'id> {
    pub id: &'id str,
    pub title: String,
    pub count: Option<usize>,
}

fn file_of(url: &str) -> &str {
    let bare = url.split(['?', '#']).next().unwrap_or(url);
    bare.rsplit('/').next().unwrap_or(bare)
}

fn scope_title(kind: &str) -> String {
    if SCOPE_KINDS.contains(&kind) {
        return t(&format!("debugger.scopes.{kind}"));
    }
    kind.to_owned()
}

impl DebuggerPage {
    /// Breakpoints stay at the foot. While running, the watched expressions take only their height and the
    /// breakpoints the rest; while paused, the stack and variables fill the space above them.
    ///
    /// shortcut: the split between the two has no drag handle, add one when its fixed share gets in the way.
    ///
    /// shortcut: rows are plain elements, not a virtual list, so a scope shows `MAX_SHOWN_VARIABLE_ROWS` at most;
    /// group long arrays in ranges, as DevTools does, if the rows past it are needed.
    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        panel_card(&palette)
            .w(px(self.sidebar_width))
            .min_w(px(ColumnSide::End.limits().min))
            .flex_shrink(1.)
            .child(self.render_side_tabs(&palette, cx))
            .map(|card| match self.side_tab {
                SideTab::Debug => card.children(self.render_debug_tab(&palette, cx)),
                SideTab::Network => card.child(self.render_network(&palette, cx)),
                SideTab::Logs => card.child(self.render_console(&palette, cx)),
                SideTab::Mocks => card.child(self.render_mocks(&palette, cx)),
            })
    }

    fn render_debug_tab(&self, palette: &Palette, cx: &mut Context<Self>) -> [Stateful<Div>; 2] {
        let is_paused = self.frames.is_some();
        let lead = match &self.frames {
            Some(frames) => self.render_call_stack(frames, palette, cx),
            None => div()
                .text_color(palette.muted_foreground)
                .child(t(if self.tab_id.is_none() {
                    "debugger.pickTab"
                } else {
                    "debugger.running"
                })),
        };
        [
            div()
                .id("debug-sidebar")
                .flex()
                .flex_col()
                .min_h_0()
                .overflow_y_scroll()
                .gap(px(0.75 * REM))
                .p(px(0.75 * REM))
                .text_size(px(TEXT_XS))
                .map(|area| {
                    if is_paused {
                        area.flex_1()
                    } else {
                        area.flex_shrink_0()
                            .max_h(relative(RUNNING_INSPECTION_SHARE))
                    }
                })
                .child(self.render_watch(palette, cx))
                .child(lead)
                .children(self.render_scopes(palette, cx)),
            div()
                .id("breakpoints-area")
                .flex()
                .flex_col()
                .min_h(px(BREAKPOINTS_MIN_HEIGHT))
                .overflow_y_scroll()
                .border_t_1()
                .border_color(palette.border)
                .p(px(0.75 * REM))
                .text_size(px(TEXT_XS))
                .map(|area| {
                    if is_paused {
                        area.flex_shrink_0().h(relative(PAUSED_BREAKPOINTS_SHARE))
                    } else {
                        area.flex_1()
                    }
                })
                .child(self.render_breakpoint_list(palette, cx)),
        ]
    }

    pub(crate) fn is_section_open(&self, id: &str) -> bool {
        !self.closed_sections.contains(id)
    }

    pub(crate) fn render_section(
        &self,
        heading: Heading,
        actions: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let Heading { id, title, count } = heading;
        let palette = *cx.palette();
        let toggled = id.to_owned();
        let header_id: SharedString = format!("section-{id}").into();
        let header = div()
            .id(header_id)
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .py(px(0.125 * REM))
            .rounded(px(ROW_RADIUS))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.muted_foreground)
            .hover(|header| header.text_color(palette.foreground))
            .on_click(
                cx.listener(move |page, _: &ClickEvent, _, cx| page.toggle_section(&toggled, cx)),
            )
            .child(chevron(self.is_section_open(id)))
            .child(div().truncate().child(title))
            .children(
                count.map(|count| div().ml_auto().pl(px(0.5 * REM)).child(count.to_string())),
            );

        div().flex().flex_col().gap(px(0.25 * REM)).child(
            div()
                .flex()
                .items_center()
                .gap(px(0.25 * REM))
                .child(header)
                .children(actions),
        )
    }

    /// Library frames fold into one line, except the one selected, which stays where it is.
    fn render_call_stack(
        &self,
        frames: &[Frame],
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let section = self.render_section(
            Heading {
                id: "stack",
                title: t("debugger.callStack"),
                count: Some(frames.len()),
            },
            Vec::new(),
            cx,
        );
        if !self.is_section_open("stack") {
            return section;
        }
        let selected = self.inspection.frame_index;
        let library_count = frames
            .iter()
            .filter(|frame| is_library_source(&frame.source_url))
            .count();
        let rows: Vec<Stateful<Div>> = frames
            .iter()
            .enumerate()
            .filter(|(index, frame)| {
                self.is_library_frames_shown
                    || *index == selected
                    || !is_library_source(&frame.source_url)
            })
            .map(|(index, frame)| self.render_frame_row(index, frame, palette, cx))
            .collect();
        let toggle =
            (library_count > 0).then(|| self.render_library_toggle(library_count, palette, cx));

        section.children(rows).children(toggle)
    }

    fn render_frame_row(
        &self,
        index: usize,
        frame: &Frame,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let title: SharedString = frame.source_url.clone().into();
        let name = if frame.name.is_empty() {
            t("debugger.anonymous")
        } else {
            frame.name.clone()
        };
        div()
            .id(("frame", index))
            .flex()
            .min_w_0()
            .justify_between()
            .gap(px(0.5 * REM))
            .px(px(0.5 * REM))
            .py(px(0.25 * REM))
            .rounded(px(ROW_RADIUS))
            .hover(|row| row.bg(palette.accent))
            .when(index == self.inspection.frame_index, |row| {
                row.bg(palette.selected)
            })
            .when(is_library_source(&frame.source_url), |row| {
                row.text_color(palette.muted_foreground)
            })
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| page.select_frame(index, cx)))
            .child(div().truncate().font_family(MONO_FONT).child(name))
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(palette.muted_foreground)
                    .child(format!("{}:{}", file_of(&frame.source_url), frame.line + 1)),
            )
    }

    fn render_library_toggle(
        &self,
        count: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label = if self.is_library_frames_shown {
            t("debugger.libraryFrames.hide")
        } else {
            t_with(
                "debugger.libraryFrames.show",
                &[("count", Param::Number(count as i64))],
            )
        };
        div()
            .id("library-frames")
            .px(px(0.5 * REM))
            .py(px(0.25 * REM))
            .rounded(px(ROW_RADIUS))
            .text_color(palette.muted_foreground)
            .hover(|row| row.bg(palette.accent).text_color(palette.foreground))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                page.is_library_frames_shown = !page.is_library_frames_shown;
                cx.notify();
            }))
            .child(label)
    }

    /// Values are evaluated again on every pause and frame change; while running there is no frame to evaluate in.
    fn render_watch(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let add = Button::new("add-watch")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::Plus).size(px(ACTION_ICON_SIZE)))
            .tooltip(t("debugger.watch.add"))
            .on_click(
                cx.listener(|page, _: &ClickEvent, window, cx| page.show_watch_input(window, cx)),
            );
        let section = self.render_section(
            Heading {
                id: "watch",
                title: t("debugger.watch.title"),
                count: Some(self.watches.len()),
            },
            vec![add.into_any_element()],
            cx,
        );
        if !self.is_section_open("watch") {
            return section;
        }
        let fallback = t(if self.frames.is_some() {
            "debugger.watch.unavailable"
        } else {
            "debugger.watch.waiting"
        });
        let watched: Vec<Variable> = self
            .watches
            .iter()
            .map(|expression| {
                self.inspection
                    .watch_values
                    .get(expression)
                    .cloned()
                    .unwrap_or_else(|| Variable {
                        name: expression.clone(),
                        value: fallback.clone(),
                        object_id: None,
                    })
            })
            .collect();
        let parent = RowParent {
            path: WATCH_PATH,
            depth: 0,
            owner: None,
        };
        let rows = variable_rows(&parent, &watched, &self.inspection.tree());
        let elements: Vec<Stateful<Div>> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let element = self.render_variable_row(WATCH_PATH, index, row, palette, cx);
                if row.depth > 0 {
                    return element;
                }
                element.child(self.render_watch_remove(index, &row.variable.name, palette, cx))
            })
            .collect();

        section
            .children(elements)
            .when(self.is_watch_input_shown, |section| {
                section.child(
                    div()
                        .font_family(MONO_FONT)
                        .on_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                page.hide_watch_input(window, cx);
                            }
                        }))
                        .child(Input::new(&self.watch_input).small()),
                )
            })
    }

    fn show_watch_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_section_open("watch") {
            self.toggle_section("watch", cx);
        }
        self.is_watch_input_shown = true;
        self.watch_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn hide_watch_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_watch_input_shown = false;
        self.watch_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn render_watch_remove(
        &self,
        index: usize,
        expression: &str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label: SharedString = t_with(
            "debugger.watch.remove",
            &[("expression", Param::Text(expression))],
        )
        .into();
        let removed = expression.to_owned();
        div()
            .id(("watch-remove", index))
            .flex_shrink_0()
            .p(px(0.125 * REM))
            .rounded(px(ROW_RADIUS))
            .invisible()
            .group_hover(row_group(WATCH_PATH, index), |button| button.visible())
            .text_color(palette.muted_foreground)
            .hover(|button| button.text_color(palette.foreground))
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                page.remove_watch(&removed, cx);
            }))
            .child(Icon::new(IconName::X).size(px(SMALL_ICON_SIZE)))
    }

    fn render_scopes(&self, palette: &Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(frame) = self.selected_frame() else {
            return Vec::new();
        };
        let scopes = frame.scopes.clone();
        scopes
            .iter()
            .enumerate()
            .map(|(index, scope)| {
                let id = format!("scope-{}", scope.kind);
                let path = scope_path(index);
                let variables = self.inspection.children.get(&path);
                let section = self.render_section(
                    Heading {
                        id: &id,
                        title: scope_title(&scope.kind),
                        count: variables.map(Vec::len),
                    },
                    Vec::new(),
                    cx,
                );
                let (Some(variables), true) = (variables, self.is_section_open(&id)) else {
                    return section;
                };
                let parent = RowParent {
                    path: &path,
                    depth: 0,
                    owner: is_editable_scope(&scope.kind).then_some(Owner::Scope {
                        number: scope.number,
                    }),
                };
                let rows = variable_rows(&parent, variables, &self.inspection.tree());
                let shown = rows.iter().take(MAX_SHOWN_VARIABLE_ROWS).enumerate();
                let cut_note = (rows.len() > MAX_SHOWN_VARIABLE_ROWS).then(|| {
                    div().text_color(palette.muted_foreground).child(t_with(
                        "debugger.variables.rowsCut",
                        &[("count", Param::Number(MAX_SHOWN_VARIABLE_ROWS as i64))],
                    ))
                });
                section
                    .children(shown.map(|(row_index, row)| {
                        self.render_variable_row(&path, row_index, row, palette, cx)
                    }))
                    .children(cut_note)
            })
            .collect()
    }

    pub(crate) fn render_variable_row(
        &self,
        list: &str,
        index: usize,
        row: &VariableRow,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let group = row_group(list, index);
        let title: SharedString = row.variable.value.clone().into();
        let value = one_line(&row.variable.value);
        let opened = row
            .variable
            .object_id
            .clone()
            .map(|object_id| (row.path.clone(), object_id));
        div()
            .id(group.clone())
            .group(group)
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .pl(px(0.25 * REM + row.depth as f32 * NESTING_INDENT))
            .pr(px(0.25 * REM))
            .py(px(0.125 * REM))
            .rounded(px(ROW_RADIUS))
            .font_family(MONO_FONT)
            .hover(|line| line.bg(palette.accent))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .when_some(opened, |line, (path, object_id)| {
                line.on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                    page.toggle_variable(&path, &object_id, cx)
                }))
            })
            .child(
                div()
                    .flex_shrink_0()
                    .when(row.variable.object_id.is_none(), |icon| icon.invisible())
                    .child(chevron(row.is_open).size(px(SMALL_ICON_SIZE))),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(NAME_MAX_SHARE))
                    .truncate()
                    .text_color(palette.primary_ink)
                    .child(row.variable.name.clone()),
            )
            .child(self.render_value(row_group(list, index), row, value, cx))
    }

    /// The value, or the field that changes it; a pencil on hover starts the change where it can be made.
    fn render_value(
        &self,
        group: SharedString,
        row: &VariableRow,
        value: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_editing = self
            .inspection
            .value_editing
            .as_ref()
            .is_some_and(|editing| editing.path == row.path);
        if is_editing {
            return render_value_field(&self.value_input, cx);
        }
        let text = div().min_w_0().flex_1().truncate().child(value);
        let Some(owner) = row.owner.clone() else {
            return text.into_any_element();
        };
        let editing = ValueEditing {
            path: row.path.clone(),
            name: row.variable.name.clone(),
            owner,
        };
        let initial_text =
            initial_edit_text(&row.variable.value, row.variable.object_id.is_some()).to_owned();
        let label: SharedString = t_with(
            "debugger.variables.edit",
            &[("name", Param::Text(&row.variable.name))],
        )
        .into();
        let palette = *cx.palette();
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .child(text)
            .child(
                div()
                    .id(SharedString::from(format!("edit-{}", row.path)))
                    .flex_shrink_0()
                    .p(px(0.125 * REM))
                    .rounded(px(ROW_RADIUS))
                    .invisible()
                    .group_hover(group, |button| button.visible())
                    .text_color(palette.muted_foreground)
                    .hover(|button| button.text_color(palette.foreground))
                    .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        page.start_value_editing(editing.clone(), initial_text.clone(), window, cx);
                    }))
                    .child(Icon::new(IconName::Pencil).size(px(SMALL_ICON_SIZE))),
            )
            .into_any_element()
    }
}

fn render_value_field(input: &Entity<InputState>, cx: &mut Context<DebuggerPage>) -> AnyElement {
    div()
        .id("value-field")
        .flex_1()
        .min_w_0()
        .on_click(|_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
            if event.keystroke.key == "escape" {
                page.inspection.value_editing = None;
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .child(Input::new(input).xsmall())
        .into_any_element()
}

/// A function's source spans lines; a row shows it on one, as the web's truncated text does.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn row_group(list: &str, index: usize) -> SharedString {
    format!("{list}-row-{index}").into()
}
