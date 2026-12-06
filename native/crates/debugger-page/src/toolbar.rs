use gpui::{
    ClickEvent, Context, Div, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Disableable as _, Icon, Selectable as _,
    button::{Button, ButtonGroup, ButtonVariants as _},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_core::debugger::Browser;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, CONTROL_RADIUS, Palette, REM, TINT_EMPHASIS, TINT_STRONG};

use crate::{
    page::{DebuggerPage, Status, browser_key},
    shortcuts::shortcuts_help,
    stepping::Step,
    urls::path_of,
};

const BAR_GAP: f32 = 0.5 * REM;
const CONTROL_HEIGHT: f32 = 2. * REM;
const DOT_SIZE: f32 = 0.5 * REM;
const ICON_SIZE: f32 = REM;
const TEXT_SM: f32 = 0.875 * REM;
const STATUS_MAX_WIDTH: f32 = 20. * REM;
const SEPARATOR_HEIGHT: f32 = 1.25 * REM;
const BROWSERS: [Browser; 2] = [Browser::Edge, Browser::Chrome];

/// The steps beside Play or Pause, with their icon and key.
const STEP_BUTTONS: [(Step, IconName, &str); 3] = [
    (Step::Over, IconName::RedoDot, "F10"),
    (Step::Into, IconName::ArrowDownToDot, "F11"),
    (Step::Out, IconName::ArrowUpFromDot, "Shift+F11"),
];

fn separator(palette: &Palette) -> Div {
    div()
        .mx(px(0.25 * REM))
        .w(px(1.))
        .h(px(SEPARATOR_HEIGHT))
        .bg(palette.border)
}

/// Running and paused share one shape, each in its own state color.
fn status_pill(palette: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(0.5 * REM))
        .h(px(CONTROL_HEIGHT))
        .max_w(px(STATUS_MAX_WIDTH))
        .px(px(0.75 * REM))
        .rounded(px(CONTROL_RADIUS))
        .text_size(px(TEXT_SM))
        .text_color(palette.foreground)
}

/// Edits run only once the page loads again, so the reload is offered until it does.
fn render_reload_button(cx: &mut Context<DebuggerPage>) -> Button {
    Button::new("reload-page")
        .primary()
        .icon(Icon::new(IconName::RefreshCw))
        .label(t("debugger.lineEdit.reloadAction"))
        .tooltip(t("debugger.lineEdit.reloadPending"))
        .on_click(cx.listener(|page, _: &ClickEvent, _, _| page.reload_page()))
}

fn is_same_browser(browser: Browser, other: Browser) -> bool {
    browser_key(browser) == browser_key(other)
}

impl DebuggerPage {
    pub(crate) fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let start = match self.status {
            Status::Connected => div()
                .flex()
                .items_center()
                .gap(px(BAR_GAP))
                .child(self.render_target_menu(&palette, cx))
                .when(self.tab_id.is_some(), |bar| {
                    bar.child(self.render_project_folder_menu(&palette, cx))
                        .child(self.render_page_edits(cx))
                })
                .when(self.line_edits.is_reload_pending, |bar| {
                    bar.child(render_reload_button(cx))
                }),
            Status::Disconnected | Status::Connecting => self.render_browser_choice(&palette, cx),
        };

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(BAR_GAP))
            .child(start)
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(BAR_GAP))
                    .children(
                        self.render_run_status(&palette, cx)
                            .into_iter()
                            .flat_map(|status| [status, separator(&palette)]),
                    )
                    .child(self.render_run_controls(cx)),
            )
            .child(separator(&palette))
            .child(shortcuts_help())
    }

    fn render_browser_choice(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let is_connecting = self.status == Status::Connecting;
        let choices =
            BROWSERS.map(|browser| {
                Button::new(browser_key(browser))
                    .outline()
                    .label(t(&format!("debugger.browsers.{}", browser_key(browser))))
                    .selected(is_same_browser(browser, self.browser))
                    .disabled(is_connecting)
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.change_browser(browser, cx)
                    }))
            });

        div()
            .flex()
            .items_center()
            .gap(px(BAR_GAP))
            .child(ButtonGroup::new("browser-choice").children(choices))
            .when(is_connecting, |bar| {
                bar.child(
                    div()
                        .text_size(px(TEXT_SM))
                        .text_color(palette.muted_foreground)
                        .child(t("debugger.connecting")),
                )
            })
    }

    fn render_run_status(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if self.tab_id.is_none() || self.status != Status::Connected {
            return None;
        }
        let Some(top) = self.frames.as_ref().and_then(|frames| frames.first()) else {
            return Some(
                status_pill(palette)
                    .bg(palette.running.opacity(TINT_STRONG))
                    .child(div().size(px(DOT_SIZE)).rounded_full().bg(palette.running))
                    .child(t("debugger.status.running")),
            );
        };
        let file = path_of(&top.source_url);
        let file = file.rsplit('/').next().unwrap_or_default();
        let place = format!("{file}:{}", top.line + 1);
        let text = t_with(
            &format!("debugger.status.{}", self.pause_reason.key()),
            &[("place", Param::Text(&place))],
        );
        let reveal = t("debugger.status.reveal");

        Some(
            div().child(
                status_pill(palette)
                    .id("run-status")
                    .bg(palette.paused.opacity(TINT_STRONG))
                    .hover(|pill| pill.bg(palette.paused.opacity(TINT_EMPHASIS)))
                    .tooltip(move |window, cx| Tooltip::new(reveal.clone()).build(window, cx))
                    .on_click(
                        cx.listener(move |page, _: &ClickEvent, _, cx| page.reveal_paused(cx)),
                    )
                    .child(
                        Icon::new(IconName::Pause)
                            .size(px(ICON_SIZE))
                            .flex_shrink_0(),
                    )
                    .child(div().truncate().child(SharedString::from(text)))
                    .child(
                        Icon::new(IconName::LocateFixed)
                            .size(px(ICON_SIZE))
                            .flex_shrink_0(),
                    ),
            ),
        )
    }

    fn render_run_controls(&self, cx: &mut Context<Self>) -> ButtonGroup {
        let is_paused = self.is_paused();
        let has_tab = self.session_id.is_some();
        let run = if is_paused {
            Button::new("resume")
                .primary()
                .icon(IconName::Play)
                .tooltip(format!("{} (F5)", t("debugger.steps.resume")))
                .on_click(cx.listener(|page, _: &ClickEvent, _, _| page.step(Step::Resume)))
        } else {
            Button::new("pause")
                .outline()
                .icon(IconName::Pause)
                .disabled(!has_tab)
                .tooltip(t("debugger.steps.pause"))
                .on_click(cx.listener(|page, _: &ClickEvent, _, _| page.pause()))
        };
        let steps = STEP_BUTTONS.map(|(step, icon, key)| {
            Button::new(step.key())
                .outline()
                .icon(icon)
                .disabled(!is_paused)
                .tooltip(format!(
                    "{} ({key})",
                    t(&format!("debugger.steps.{}", step.key()))
                ))
                .on_click(cx.listener(move |page, _: &ClickEvent, _, _| page.step(step)))
        });

        ButtonGroup::new("run-controls").child(run).children(steps)
    }

    pub(crate) fn reveal_paused(&mut self, cx: &mut Context<Self>) {
        let Some(top) = self.frames.as_ref().and_then(|frames| frames.first()) else {
            return;
        };
        let (url, line) = (top.source_url.clone(), top.line);
        self.open_source(&url, Some(line), cx);
    }
}
