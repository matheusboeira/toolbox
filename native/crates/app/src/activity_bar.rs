use debugger_page::{DebuggerPage, FilesPanel};
use gpui::{
    ClickEvent, Context, Div, Entity, EventEmitter, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{Icon, ThemeMode, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, CONTROL_RADIUS, Palette, REM, TINT_EMPHASIS, TINT_LIGHT};

const BAR_WIDTH: f32 = 3. * REM;
const ITEM_SIZE: f32 = 2.5 * REM;
const ITEM_ICON_SIZE: f32 = 1.25 * REM;
const SWAP_BADGE_SIZE: f32 = 0.75 * REM;
const SWAP_ICON_SIZE: f32 = 0.625 * REM;
const SWAP_BADGE_INSET: f32 = 0.125 * REM;
const SWAP_BADGE_RADIUS: f32 = 0.375 * REM;
const SEPARATOR_WIDTH: f32 = 1.5 * REM;
const CURRENT_MARK_WIDTH: f32 = 2.;
const CURRENT_MARK_INSET: f32 = 0.5 * REM;
const CURRENT_MARK_OFFSET: f32 = 0.25 * REM;
const COUNT_INSET: f32 = 0.125 * REM;
const COUNT_MIN_WIDTH: f32 = REM;
const COUNT_TEXT: f32 = 0.65 * REM;
const DISABLED_OPACITY: f32 = 0.4;

/// The pages built so far, in the picker's order. A new utility is a new variant here and a new arm in the window's
/// page match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppPage {
    Debugger,
    Search,
    Json,
}

impl AppPage {
    pub const ALL: [Self; 3] = [Self::Debugger, Self::Search, Self::Json];

    pub fn icon(self) -> IconName {
        match self {
            Self::Debugger => IconName::Bug,
            Self::Search => IconName::Search,
            Self::Json => IconName::Braces,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Debugger => "debugger",
            Self::Search => "search",
            Self::Json => "json",
        }
    }

    pub fn title(self) -> String {
        t(&format!("pages.{}.title", self.key()))
    }

    pub fn description(self) -> String {
        t(&format!("pages.{}.description", self.key()))
    }

    /// The digit that opens the page with Ctrl, the same as in the web UI, where the Debugger is Ctrl+1.
    pub fn shortcut_digit(self) -> u8 {
        match self {
            Self::Debugger => 1,
            Self::Search => 2,
            Self::Json => 3,
        }
    }

    pub fn from_shortcut_digit(digit: u8) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|page| page.shortcut_digit() == digit)
    }
}

/// The picker button asks the window to open the tool picker.
pub struct PickerRequested;

/// The tool picker's button first, then the panels of the tool in front, the theme toggle at the bottom, as in the
/// web UI.
pub struct ActivityBar {
    page: AppPage,
    debugger: Option<Entity<DebuggerPage>>,
    _debugger_changes: Option<Subscription>,
}

impl EventEmitter<PickerRequested> for ActivityBar {}

impl ActivityBar {
    pub fn new(page: AppPage) -> Self {
        Self {
            page,
            debugger: None,
            _debugger_changes: None,
        }
    }

    pub fn set_page(&mut self, page: AppPage, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    /// The debugger's panel icons follow its state: which panel is open, the counts, the connection.
    pub fn set_debugger(&mut self, debugger: Entity<DebuggerPage>, cx: &mut Context<Self>) {
        self._debugger_changes = Some(cx.observe(&debugger, |_, _, cx| cx.notify()));
        self.debugger = Some(debugger);
        cx.notify();
    }

    fn render_debugger_panels(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let debugger = self
            .debugger
            .clone()
            .filter(|_| self.page == AppPage::Debugger)?;
        let page = debugger.read(cx);
        let is_ready = page.are_files_panels_ready();
        let current = page.files_panel();
        let counts = FilesPanel::ALL.map(|panel| page.files_panel_count(panel));
        let separator = div()
            .my(px(0.25 * REM))
            .w(px(SEPARATOR_WIDTH))
            .h(px(1.))
            .bg(palette.sidebar_border);
        let buttons = FilesPanel::ALL
            .into_iter()
            .zip(counts)
            .map(|(panel, count)| {
                let state = PanelState {
                    is_current: is_ready && current == Some(panel),
                    is_ready,
                    count,
                };
                self.render_panel_button(panel, state, debugger.clone(), palette, cx)
            });
        Some(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(0.25 * REM))
                .child(separator)
                .children(buttons),
        )
    }

    fn render_panel_button(
        &self,
        panel: FilesPanel,
        state: PanelState,
        debugger: Entity<DebuggerPage>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label_key = if state.is_ready {
            format!("app.panels.{}", panel.key())
        } else {
            "app.panels.needsConnection".to_owned()
        };
        let (hover_color, hover_background) = (palette.sidebar_foreground, palette.sidebar_accent);
        let (count_background, count_color) = count_colors(panel, palette);
        activity_item(panel.key(), t(&label_key))
            .text_color(if state.is_current {
                palette.sidebar_foreground
            } else {
                palette.muted_foreground
            })
            .child(Icon::new(panel.icon()).size(px(ITEM_ICON_SIZE)))
            .when(!state.is_ready, |item| item.opacity(DISABLED_OPACITY))
            .when(state.is_ready, |item| {
                item.hover(move |item| item.bg(hover_background).text_color(hover_color))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        debugger.update(cx, |page, cx| page.toggle_files_panel(panel, cx));
                    }))
            })
            .when(state.is_current, |item| {
                item.child(
                    div()
                        .absolute()
                        .top(px(CURRENT_MARK_INSET))
                        .bottom(px(CURRENT_MARK_INSET))
                        .left(px(-CURRENT_MARK_OFFSET))
                        .w(px(CURRENT_MARK_WIDTH))
                        .rounded_full()
                        .bg(palette.primary_ink),
                )
            })
            .children(state.count.map(|count| {
                div()
                    .absolute()
                    .right(px(COUNT_INSET))
                    .bottom(px(COUNT_INSET))
                    .min_w(px(COUNT_MIN_WIDTH))
                    .px(px(0.25 * REM))
                    .rounded_full()
                    .bg(count_background)
                    .text_color(count_color)
                    .text_size(px(COUNT_TEXT))
                    .line_height(px(REM))
                    .text_center()
                    .child(count.to_string())
            }))
    }

    fn render_picker_button(&self, palette: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = t_with(
            "app.picker.change",
            &[("tool", Param::Text(&self.page.title()))],
        );

        activity_item("tool-picker", label)
            .border_1()
            .border_color(palette.primary.opacity(TINT_EMPHASIS))
            .bg(palette.primary.opacity(TINT_LIGHT))
            .text_color(palette.primary_ink)
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(PickerRequested)))
            .child(Icon::new(self.page.icon()).size(px(ITEM_ICON_SIZE)))
            .child(
                div()
                    .absolute()
                    .right(px(SWAP_BADGE_INSET))
                    .bottom(px(SWAP_BADGE_INSET))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(SWAP_BADGE_SIZE))
                    .rounded(px(SWAP_BADGE_RADIUS))
                    .bg(palette.sidebar)
                    .text_color(palette.muted_foreground)
                    .child(Icon::new(IconName::ArrowLeftRight).size(px(SWAP_ICON_SIZE))),
            )
    }

    fn render_theme_toggle(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let (next, label_key, icon) = if palette.is_dark {
            (ThemeMode::Light, "app.theme.light", IconName::Sun)
        } else {
            (ThemeMode::Dark, "app.theme.dark", IconName::Moon)
        };
        let hover_color = palette.sidebar_foreground;
        let hover_background = palette.sidebar_accent;

        activity_item("theme-toggle", t(label_key))
            .mt_auto()
            .text_color(palette.muted_foreground)
            .hover(move |item| item.bg(hover_background).text_color(hover_color))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| toolbox_theme::apply(next, cx)))
            .child(Icon::new(icon).size(px(ITEM_ICON_SIZE)))
    }
}

impl Render for ActivityBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();

        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.25 * REM))
            .w(px(BAR_WIDTH))
            .py(px(0.5 * REM))
            .border_r_1()
            .border_color(palette.sidebar_border)
            .bg(palette.sidebar)
            .text_color(palette.sidebar_foreground)
            .child(self.render_picker_button(&palette, cx))
            .children(self.render_debugger_panels(&palette, cx))
            .child(self.render_theme_toggle(&palette, cx))
    }
}

/// One size for every item of the bar, so the picker, the panels and the theme toggle line up.
fn activity_item(id: &'static str, label: String) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(px(ITEM_SIZE))
        .rounded(px(CONTROL_RADIUS))
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
}

struct PanelState {
    is_current: bool,
    is_ready: bool,
    count: Option<usize>,
}

fn count_colors(panel: FilesPanel, palette: &Palette) -> (Hsla, Hsla) {
    match panel {
        FilesPanel::Files => (palette.muted, palette.foreground),
        FilesPanel::Search => (palette.primary, palette.primary_foreground),
        FilesPanel::Edited => (palette.edited, palette.background),
    }
}
