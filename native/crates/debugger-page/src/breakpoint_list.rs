use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, transparent_black,
};
use gpui_component::{
    Disableable as _, Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{MONO_FONT, Palette, REM, TINT_LIGHT, TINT_STRONG};

use crate::{
    breakpoint_groups::{BreakpointGroup, BreakpointRow, breakpoint_groups},
    breakpoints::{Rule, RuleEditing},
    page::DebuggerPage,
    sidebar::Heading,
    urls::path_of,
};

const ROW_RADIUS: f32 = 0.375 * REM;
const ICON_SIZE: f32 = 0.875 * REM;
const ROW_INDENT: f32 = 0.75 * REM;
const RULE_INDENT: f32 = 2.25 * REM;
const SECTION_ID: &str = "breakpoints";

fn rule_text_key(rule: Rule, part: &str) -> String {
    format!("debugger.breakpoints.rules.{}.{part}", rule.key())
}

impl DebuggerPage {
    pub(crate) fn render_breakpoint_list(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let heading = Heading {
            id: SECTION_ID,
            title: t("debugger.breakpoints.title"),
            count: Some(self.breakpoints.len()),
        };
        let mut actions = vec![self.render_activate_toggle(cx)];
        actions.extend(self.render_remove_all(palette, cx));
        let section = self.render_section(heading, actions, cx);
        if !self.is_section_open(SECTION_ID) {
            return section;
        }
        let groups = breakpoint_groups(&self.breakpoints, &self.sources);
        if groups.is_empty() {
            return section.child(
                div()
                    .px(px(0.25 * REM))
                    .text_color(palette.muted_foreground)
                    .child(t("debugger.breakpoints.empty")),
            );
        }
        section.children(
            groups
                .iter()
                .map(|group| self.render_breakpoint_group(group, palette, cx)),
        )
    }

    fn render_activate_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = t(if self.are_breakpoints_active {
            "debugger.breakpoints.deactivate"
        } else {
            "debugger.breakpoints.activate"
        });
        Button::new("activate-breakpoints")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::CircleOff).size(px(ICON_SIZE)))
            .selected(!self.are_breakpoints_active)
            .tooltip(label)
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                page.activate_breakpoints(!page.are_breakpoints_active, cx)
            }))
            .into_any_element()
    }

    /// Removing every breakpoint cannot be undone, so it asks once more in place: check removes, X keeps them.
    fn render_remove_all(&self, palette: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let is_empty = self.breakpoints.is_empty();
        if !self.is_confirming_remove_all || is_empty {
            let ask = Button::new("remove-all-breakpoints")
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::Trash).size(px(ICON_SIZE)))
                .disabled(is_empty)
                .tooltip(t("debugger.breakpoints.removeAll"))
                .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                    page.is_confirming_remove_all = true;
                    cx.notify();
                }));
            return vec![ask.into_any_element()];
        }
        let destructive = palette.destructive;
        let destructive_ghost = ButtonCustomVariant::new(cx)
            .color(transparent_black())
            .foreground(destructive)
            .hover_foreground(destructive)
            .hover(destructive.opacity(TINT_LIGHT))
            .active(destructive.opacity(TINT_STRONG));
        let confirm = Button::new("confirm-remove-all")
            .custom(destructive_ghost)
            .xsmall()
            .icon(Icon::new(IconName::Check).size(px(ICON_SIZE)))
            .tooltip(t("debugger.breakpoints.confirmRemoveAll"))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                page.is_confirming_remove_all = false;
                page.remove_all_breakpoints(cx);
            }));
        let cancel = Button::new("cancel-remove-all")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::X).size(px(ICON_SIZE)))
            .tooltip(t("debugger.breakpoints.cancelRemoveAll"))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                page.is_confirming_remove_all = false;
                cx.notify();
            }));
        vec![confirm.into_any_element(), cancel.into_any_element()]
    }

    fn render_breakpoint_group(
        &self,
        group: &BreakpointGroup,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let title: SharedString = format!("{}{}", group.folder, group.name).into();
        let header_id: SharedString = format!("breakpoint-file-{}", group.source_url).into();
        div()
            .flex()
            .flex_col()
            .when(!self.are_breakpoints_active, |group| {
                group.text_color(palette.muted_foreground)
            })
            .child(
                div()
                    .id(header_id)
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(0.375 * REM))
                    .px(px(0.25 * REM))
                    .pt(px(0.375 * REM))
                    .pb(px(0.125 * REM))
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(group.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(palette.muted_foreground)
                            .child(group.folder.clone()),
                    )
                    .child(
                        div()
                            .ml_auto()
                            .flex_shrink_0()
                            .text_color(palette.muted_foreground)
                            .child(group.rows.len().to_string()),
                    ),
            )
            .children(
                group
                    .rows
                    .iter()
                    .map(|row| self.render_breakpoint_row(row, palette, cx)),
            )
    }

    /// While every breakpoint is deactivated, the boxes show none of them on and wait, keeping each one's own choice.
    fn render_breakpoint_row(
        &self,
        row: &BreakpointRow,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let breakpoint = &row.breakpoint;
        let key = breakpoint.key();
        let number = breakpoint.line + 1;
        let shown = if row.preview.is_empty() {
            t_with(
                "debugger.breakpoints.line",
                &[("line", Param::Number(i64::from(number)))],
            )
        } else {
            row.preview.clone()
        };
        let preview: SharedString = row.preview.clone().into();
        let (url, line) = (breakpoint.source_url.clone(), breakpoint.line);
        let line_row = div()
            .id(SharedString::from(format!("breakpoint-{key}")))
            .flex()
            .items_center()
            .gap(px(0.5 * REM))
            .pl(px(ROW_INDENT))
            .pr(px(0.25 * REM))
            .rounded(px(ROW_RADIUS))
            .hover(|line| line.bg(palette.accent))
            .child(self.render_breakpoint_check(row, cx))
            .child(
                div()
                    .id(SharedString::from(format!("breakpoint-open-{key}")))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .justify_between()
                    .gap(px(0.5 * REM))
                    .py(px(0.25 * REM))
                    .font_family(MONO_FONT)
                    .tooltip(move |window, cx| Tooltip::new(preview.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.open_source(&url, Some(line), cx)
                    }))
                    .child(div().truncate().child(shown))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(palette.muted_foreground)
                            .child(number.to_string()),
                    ),
            )
            .context_menu(self.rule_menu(&key, breakpoint.rule(), cx));

        div()
            .flex()
            .flex_col()
            .child(line_row)
            .children(self.render_rule(row, palette, cx))
    }

    fn render_breakpoint_check(&self, row: &BreakpointRow, cx: &mut Context<Self>) -> AnyElement {
        let breakpoint = &row.breakpoint;
        let key = breakpoint.key();
        let label: SharedString = t_with(
            "debugger.breakpoints.switch",
            &[
                ("file", Param::Text(&path_of(&breakpoint.source_url))),
                ("line", Param::Number(i64::from(breakpoint.line + 1))),
            ],
        )
        .into();
        let page = cx.entity().downgrade();
        div()
            .id(SharedString::from(format!("breakpoint-check-{key}")))
            .flex_shrink_0()
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .child(
                Checkbox::new(SharedString::from(format!("breakpoint-box-{key}")))
                    .checked(self.are_breakpoints_active && breakpoint.is_on())
                    .disabled(!self.are_breakpoints_active)
                    .on_click(move |is_checked, window, cx| {
                        page.update(cx, |page, cx| {
                            page.switch_breakpoint(&key, *is_checked, window, cx)
                        })
                        .ok();
                    }),
            )
            .into_any_element()
    }

    fn rule_menu(
        &self,
        key: &str,
        current: Option<Rule>,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let page = cx.entity().downgrade();
        let key = key.to_owned();
        move |menu, _, _| {
            let edits = Rule::ALL.map(|rule| {
                let (page, key) = (page.clone(), key.clone());
                PopupMenuItem::new(t(&rule_text_key(rule, "action"))).on_click(
                    move |_, window, cx| {
                        let editing = RuleEditing {
                            key: key.clone(),
                            rule,
                        };
                        page.update(cx, |page, cx| page.start_rule_editing(editing, window, cx))
                            .ok();
                    },
                )
            });
            let (page, key) = (page.clone(), key.clone());
            let clear = PopupMenuItem::new(t("debugger.breakpoints.rules.clear"))
                .disabled(current.is_none())
                .on_click(move |_, window, cx| {
                    let Some(rule) = current else {
                        return;
                    };
                    let editing = RuleEditing {
                        key: key.clone(),
                        rule,
                    };
                    page.update(cx, |page, cx| {
                        page.set_breakpoint_rule(&editing, "", window, cx)
                    })
                    .ok();
                });
            edits.into_iter().fold(menu, PopupMenu::item).item(clear)
        }
    }

    /// The rule under its breakpoint: the field while it is written, else its text, which a click edits.
    fn render_rule(
        &self,
        row: &BreakpointRow,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let key = row.breakpoint.key();
        if self
            .rule_editing
            .as_ref()
            .is_some_and(|editing| editing.key == key)
        {
            return Some(render_rule_field(&self.rule_input, cx));
        }
        let rule = row.breakpoint.rule()?;
        let text = row.breakpoint.rule_text(rule).unwrap_or_default();
        let shown = t_with(
            &rule_text_key(rule, "shown"),
            &[("text", Param::Text(text))],
        );
        let editing = RuleEditing {
            key: key.clone(),
            rule,
        };
        let rule_line = div()
            .id(SharedString::from(format!("breakpoint-rule-{key}")))
            .pl(px(RULE_INDENT))
            .pb(px(0.25 * REM))
            .truncate()
            .font_family(MONO_FONT)
            .text_color(palette.muted_foreground)
            .hover(|line| line.text_color(palette.foreground))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.start_rule_editing(editing.clone(), window, cx)
            }))
            .child(shown);
        Some(rule_line.into_any_element())
    }

    pub(crate) fn start_rule_editing(
        &mut self,
        editing: RuleEditing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self
            .breakpoints
            .iter()
            .find(|breakpoint| breakpoint.key() == editing.key)
            .and_then(|breakpoint| breakpoint.rule_text(editing.rule))
            .unwrap_or_default()
            .to_owned();
        let placeholder = t(&rule_text_key(editing.rule, "placeholder"));
        self.rule_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        self.rule_editing = Some(editing);
        cx.notify();
    }

    /// Enter or leaving the field keeps the text; Escape drops it.
    pub(crate) fn rule_input_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            return;
        }
        let Some(editing) = self.rule_editing.take() else {
            return;
        };
        let text = input.read(cx).value().to_string();
        self.set_breakpoint_rule(&editing, &text, window, cx);
    }
}

fn render_rule_field(input: &Entity<InputState>, cx: &mut Context<DebuggerPage>) -> AnyElement {
    div()
        .pl(px(RULE_INDENT))
        .py(px(0.25 * REM))
        .font_family(MONO_FONT)
        .capture_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
            if event.keystroke.key == "escape" {
                page.rule_editing = None;
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .child(Input::new(input).small())
        .into_any_element()
}
