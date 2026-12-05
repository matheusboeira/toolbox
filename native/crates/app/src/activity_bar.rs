use gpui::{
    ClickEvent, Context, Div, EventEmitter, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use gpui_component::{Icon, ThemeMode, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, Palette, REM, TINT_EMPHASIS, TINT_LIGHT};

const BAR_WIDTH: f32 = 3. * REM;
const ITEM_SIZE: f32 = 2.5 * REM;
const ITEM_ICON_SIZE: f32 = 1.25 * REM;
const ITEM_RADIUS: f32 = 0.625 * REM;
const SWAP_BADGE_SIZE: f32 = 0.75 * REM;
const SWAP_ICON_SIZE: f32 = 0.625 * REM;
const SWAP_BADGE_INSET: f32 = 0.125 * REM;
const SWAP_BADGE_RADIUS: f32 = 0.375 * REM;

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

/// The tool picker's button first, the theme toggle at the bottom, as in the web UI.
pub struct ActivityBar {
    page: AppPage,
}

impl EventEmitter<PickerRequested> for ActivityBar {}

impl ActivityBar {
    pub fn new(page: AppPage) -> Self {
        Self { page }
    }

    pub fn set_page(&mut self, page: AppPage, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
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
            .child(self.render_theme_toggle(&palette, cx))
    }
}

/// One size for every item of the bar, so the picker and the theme toggle line up.
fn activity_item(id: &'static str, label: String) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(px(ITEM_SIZE))
        .rounded(px(ITEM_RADIUS))
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
}
