use gpui::{
    ClickEvent, Context, Div, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{Icon, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{Palette, REM};

use crate::{files::PANEL_HEADER_HEIGHT, page::DebuggerPage};

pub const SIDE_TAB_KEY: &str = "toolbox.debugger.sideTab";
const TAB_ICON_SIZE: f32 = 18.;
const TAB_UNDERLINE: f32 = 2.;
const COUNT_TOP: f32 = 0.375 * REM;
const COUNT_MIN_WIDTH: f32 = REM;
const COUNT_TEXT: f32 = 0.65 * REM;

/// The side column's tabs, stored by the same keys as the web UI's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideTab {
    Debug,
    Network,
    Logs,
    Mocks,
}

impl SideTab {
    const ALL: [Self; 4] = [Self::Debug, Self::Network, Self::Logs, Self::Mocks];

    pub fn key(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Network => "network",
            Self::Logs => "logs",
            Self::Mocks => "mocks",
        }
    }

    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|tab| tab.key() == key)
            .unwrap_or(Self::Debug)
    }

    fn icon(self) -> IconName {
        match self {
            Self::Debug => IconName::Bug,
            Self::Network => IconName::ArrowDownUp,
            Self::Logs => IconName::SquareTerminal,
            Self::Mocks => IconName::FlaskConical,
        }
    }
}

impl DebuggerPage {
    /// Pausing brings the stack and variables forward, wherever the user was.
    pub(crate) fn show_side_tab(&mut self, tab: SideTab, cx: &mut Context<Self>) {
        self.side_tab = tab;
        let _ = cx.store_mut().set(SIDE_TAB_KEY, &tab.key());
        cx.notify();
    }

    pub(crate) fn render_side_tabs(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_end()
            .gap(px(0.125 * REM))
            .h(px(PANEL_HEADER_HEIGHT))
            .px(px(0.375 * REM))
            .border_b_1()
            .border_color(palette.border)
            .children(
                SideTab::ALL
                    .into_iter()
                    .map(|tab| self.render_side_tab(tab, palette, cx)),
            )
    }

    fn render_side_tab(
        &self,
        tab: SideTab,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label: SharedString = t(&format!("debugger.panel.{}", tab.key())).into();
        let (count, count_key, count_color) = match tab {
            SideTab::Debug => (0, "", palette.destructive),
            SideTab::Network => (
                self.network.failed_count(),
                "debugger.network.failedCount",
                palette.destructive,
            ),
            SideTab::Logs => (
                self.console.error_count(),
                "debugger.console.errorCount",
                palette.destructive,
            ),
            SideTab::Mocks => (
                self.mocks.on_count(),
                "debugger.mocks.onCount",
                palette.edited,
            ),
        };
        panel_tab(tab.icon(), label, self.side_tab == tab, palette)
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| page.show_side_tab(tab, cx)))
            .when(count > 0, |item| {
                item.child(render_tab_count(count, count_key, count_color, palette))
            })
    }
}

/// An icon tab of a card's header, underlined while it is the one shown.
pub(crate) fn panel_tab(
    icon: IconName,
    label: SharedString,
    is_current: bool,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.foreground;
    div()
        .id(label.clone())
        .relative()
        .flex()
        .items_center()
        .h_full()
        .px(px(0.625 * REM))
        .cursor_pointer()
        .text_color(if is_current {
            palette.foreground
        } else {
            palette.muted_foreground
        })
        .hover(move |item| item.text_color(hover))
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .child(Icon::new(icon).size(px(TAB_ICON_SIZE)))
        .when(is_current, |item| {
            item.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(TAB_UNDERLINE))
                    .bg(palette.primary),
            )
        })
}

pub(crate) fn render_tab_count(
    count: usize,
    title_key: &str,
    color: Hsla,
    palette: &Palette,
) -> Stateful<Div> {
    let title: SharedString = t_with(title_key, &[("count", Param::Number(count as i64))]).into();
    div()
        .id(SharedString::from(format!("tab-count-{title_key}")))
        .absolute()
        .top(px(COUNT_TOP))
        .right_0()
        .min_w(px(COUNT_MIN_WIDTH))
        .px(px(0.25 * REM))
        .rounded_full()
        .bg(color)
        .text_color(palette.background)
        .text_size(px(COUNT_TEXT))
        .line_height(px(REM))
        .text_center()
        .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
        .child(count.to_string())
}
