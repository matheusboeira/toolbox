use gpui::{
    ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::Input,
    switch::Switch,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, format_bytes, t, t_with};
use toolbox_theme::{MONO_FONT, Palette, REM, TINT_EMPHASIS, TINT_LIGHT};

use crate::{
    files::TEXT_XS,
    mock_rules::{MockRule, new_mock_rule, shadowing_rule},
    mocks::new_rule_id,
    page::DebuggerPage,
};

const FIRST_ERROR_STATUS: u16 = 400;
const DIMMED_OPACITY: f32 = 0.55;
const NOTICE_RADIUS: f32 = 0.5 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const ICON_SIZE: f32 = 0.875 * REM;

fn count(value: usize) -> Param<'static> {
    Param::Number(value as i64)
}

impl DebuggerPage {
    pub(crate) fn render_mocks(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .p(px(0.5 * REM))
            .text_size(px(TEXT_XS));
        if let Some(editor) = &self.mocks.editor {
            return content.child(self.render_mock_editor(editor, palette, cx));
        }
        let filter = self.mocks.filter_input.read(cx).value().to_lowercase();
        let shown: Vec<&MockRule> = self
            .mocks
            .rules
            .iter()
            .filter(|rule| rule.url_part.to_lowercase().contains(&filter))
            .collect();
        content
            .child(self.render_mocks_bar(cx))
            .child(self.render_mocking_notice(palette, cx))
            .child(self.render_rule_list(&shown, palette, cx))
            .child(self.render_mocks_footer(palette))
    }

    fn render_mocks_bar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(0.5 * REM))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.mocks.filter_input).small().cleanable(true)),
            )
            .child(
                Button::new("mock-new")
                    .primary()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .label(t("debugger.mocks.new"))
                    .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                        page.open_mock(new_mock_rule(new_rule_id()), window, cx)
                    })),
            )
            .child(self.render_mocks_file_menu(cx))
    }

    /// The switch for every rule sits where the eye lands first: paused, no rule answers, whatever its own switch says.
    fn render_mocking_notice(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let notice = div()
            .flex()
            .flex_shrink_0()
            .items_start()
            .gap(px(0.5 * REM))
            .p(px(0.5 * REM))
            .rounded(px(NOTICE_RADIUS))
            .text_color(palette.foreground);
        if !self.mocks.is_mocking {
            return notice
                .items_center()
                .bg(palette.paused.opacity(TINT_LIGHT))
                .child(notice_icon(IconName::Pause, palette.paused))
                .child(div().flex_1().min_w_0().child(t("debugger.mocks.paused")))
                .child(
                    Button::new("mock-resume")
                        .outline()
                        .xsmall()
                        .label(t("debugger.mocks.resume"))
                        .on_click(
                            cx.listener(|page, _: &ClickEvent, _, cx| {
                                page.change_mocking(true, cx)
                            }),
                        ),
                );
        }
        notice
            .bg(palette.edited.opacity(TINT_LIGHT))
            .child(notice_icon(IconName::Globe, palette.edited))
            .child(div().flex_1().min_w_0().child(t("debugger.mocks.global")))
            .child(
                Switch::new("mock-pause")
                    .small()
                    .checked(true)
                    .tooltip(t("debugger.mocks.pause"))
                    .on_click(
                        cx.listener(|page, is_on: &bool, _, cx| page.change_mocking(*is_on, cx)),
                    ),
            )
    }

    fn render_rule_list(
        &self,
        shown: &[&MockRule],
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let list = div()
            .id("mock-rules")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(1.))
            .track_focus(&self.mocks.list_focus)
            .on_key_down(cx.listener(Self::move_rule_by_key))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|page, _: &gpui::MouseUpEvent, _, cx| page.finish_rule_drag(cx)),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|page, _: &gpui::MouseUpEvent, _, cx| page.cancel_rule_drag(cx)),
            )
            .when(!self.mocks.is_mocking, |list| list.opacity(DIMMED_OPACITY));
        if shown.is_empty() {
            let key = if self.mocks.rules.is_empty() {
                "debugger.mocks.empty"
            } else {
                "debugger.mocks.noMatch"
            };
            return list.child(
                div()
                    .p(px(0.5 * REM))
                    .text_color(palette.muted_foreground)
                    .child(t(key)),
            );
        }
        list.children(
            shown
                .iter()
                .map(|rule| self.render_rule_row(rule, palette, cx)),
        )
    }

    fn render_rule_row(
        &self,
        rule: &MockRule,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let is_error = rule.status >= FIRST_ERROR_STATUS;
        let switch_key = if rule.is_on {
            "debugger.mocks.turnOff"
        } else {
            "debugger.mocks.turnOn"
        };
        let (id, opened) = (rule.id.clone(), rule.clone());
        let title: SharedString = rule.url_part.clone().into();
        let order = &self.mocks.order;
        let is_drop_target = order.drop_target.as_deref() == Some(rule.id.as_str())
            && order.dragging.as_deref() != Some(rule.id.as_str());
        div()
            .id(SharedString::from(format!("mock-rule-{}", rule.id)))
            .flex()
            .items_start()
            .gap(px(0.5 * REM))
            .pl(px(0.125 * REM))
            .pr(px(0.5 * REM))
            .py(px(0.375 * REM))
            .rounded(px(ROW_RADIUS))
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .hover(|row| row.bg(palette.accent))
            .when(is_drop_target, |row| {
                row.bg(palette.accent)
                    .border_color(palette.primary.opacity(TINT_EMPHASIS))
            })
            .on_mouse_move(self.rule_drag_listener(&rule.id, cx))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.open_mock(opened.clone(), window, cx)
            }))
            .child(self.render_rule_grip(&rule.id, palette, cx))
            .child(
                div()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Switch::new(SharedString::from(format!("mock-switch-{}", rule.id)))
                            .small()
                            .checked(rule.is_on)
                            .tooltip(t(switch_key))
                            .on_click(cx.listener(move |page, is_on: &bool, _, cx| {
                                cx.stop_propagation();
                                page.switch_rule(&id, *is_on, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(0.125 * REM))
                    .child(render_rule_line(rule, is_error, palette))
                    .child(self.render_rule_detail(rule, palette)),
            )
    }

    fn render_rule_detail(&self, rule: &MockRule, palette: &Palette) -> Div {
        let hits = self.mocks.hits.get(&rule.id).copied().unwrap_or_default();
        let hit_text = if rule.is_on {
            t_with(
                "debugger.mocks.hits",
                &[("count", Param::Number(hits as i64))],
            )
        } else {
            t("debugger.mocks.off")
        };
        let shadowing = rule
            .is_on
            .then(|| shadowing_rule(&self.mocks.rules, rule))
            .flatten();
        let script_error = self.mocks.script_errors.get(&rule.id);
        let detail = match (shadowing, script_error) {
            (Some(earlier), _) => div()
                .min_w_0()
                .truncate()
                .text_color(palette.destructive)
                .child(t_with(
                    "debugger.mocks.shadowed",
                    &[("rule", earlier.url_part.as_str().into())],
                ))
                .into_any_element(),
            (None, Some(error)) => {
                let error: SharedString = error.clone().into();
                div()
                    .id(SharedString::from(format!("mock-script-error-{}", rule.id)))
                    .min_w_0()
                    .truncate()
                    .text_color(palette.destructive)
                    .tooltip(move |window, cx| Tooltip::new(error.clone()).build(window, cx))
                    .child(t("debugger.mocks.scriptError"))
                    .into_any_element()
            }
            (None, None) => div()
                .min_w_0()
                .truncate()
                .child(body_detail(rule))
                .into_any_element(),
        };
        div()
            .flex()
            .gap(px(0.5 * REM))
            .text_color(palette.muted_foreground)
            .child(
                div()
                    .flex_shrink_0()
                    .when(rule.is_on && hits > 0, |hits| {
                        hits.text_color(palette.edited)
                    })
                    .child(hit_text),
            )
            .child(detail)
    }

    fn render_mocks_footer(&self, palette: &Palette) -> Div {
        let on = self.mocks.rules.iter().filter(|rule| rule.is_on).count();
        let hits: u64 = self.mocks.hits.values().sum();
        let state = if self.mocks.is_mocking {
            t_with(
                "debugger.mocks.onSummary",
                &[("on", count(on)), ("total", count(self.mocks.rules.len()))],
            )
        } else {
            t("debugger.mocks.pausedSummary")
        };
        let hits = t_with(
            "debugger.mocks.hitsSummary",
            &[("count", Param::Number(hits as i64))],
        );
        div()
            .flex_shrink_0()
            .pt(px(0.5 * REM))
            .border_t_1()
            .border_color(palette.border)
            .text_color(palette.muted_foreground)
            .truncate()
            .child(format!("{state} · {hits}"))
    }
}

fn notice_icon(icon: IconName, color: gpui::Hsla) -> Icon {
    Icon::new(icon)
        .size(px(ICON_SIZE))
        .flex_shrink_0()
        .mt(px(0.125 * REM))
        .text_color(color)
}

fn render_rule_line(rule: &MockRule, is_error: bool, palette: &Palette) -> Div {
    let method = match rule.method {
        crate::mock_rules::MockMethod::Any => t("debugger.mocks.anyMethod"),
        method => method.key().to_owned(),
    };
    let url_part = if rule.url_part.is_empty() {
        t("debugger.mocks.untitled")
    } else {
        rule.url_part.clone()
    };
    div()
        .flex()
        .gap(px(0.5 * REM))
        .font_family(MONO_FONT)
        .when(!rule.is_on, |line| line.opacity(DIMMED_OPACITY))
        .child(
            div()
                .flex_shrink_0()
                .text_color(palette.muted_foreground)
                .child(method),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.foreground)
                .child(url_part),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_color(if is_error {
                    palette.destructive
                } else {
                    palette.foreground
                })
                .child(rule.status.to_string()),
        )
}

fn body_detail(rule: &MockRule) -> String {
    if rule.delay_milliseconds > 0 {
        let delay = Param::Number(rule.delay_milliseconds as i64);
        return t_with("debugger.mocks.delay", &[("milliseconds", delay)]);
    }
    if rule.body_mode == crate::mock_rules::BodyMode::Javascript {
        return t("debugger.mocks.script");
    }
    if rule.body.is_empty() {
        return t("debugger.mocks.emptyBody");
    }
    let size = format_bytes(rule.body.len() as u64);
    t_with("debugger.mocks.bodySize", &[("size", size.as_str().into())])
}
