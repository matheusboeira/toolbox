use gpui::{
    ClickEvent, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px,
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

/// The pages built so far. A new utility is a new variant here and a new arm in the window's page match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppPage {
    Json,
}

impl AppPage {
    fn icon(self) -> IconName {
        match self {
            Self::Json => IconName::Braces,
        }
    }

    pub fn title(self) -> String {
        match self {
            Self::Json => t("pages.json.title"),
        }
    }
}

/// The tool picker's button first, the theme toggle at the bottom, as in the web UI.
pub struct ActivityBar {
    page: AppPage,
}

impl ActivityBar {
    pub fn new(page: AppPage) -> Self {
        Self { page }
    }

    /// shortcut: the button shows the current tool but opens no picker yet, build the picker when a second page is
    /// ported.
    fn render_picker_button(&self, palette: &Palette) -> Stateful<Div> {
        let label = t_with(
            "app.picker.change",
            &[("tool", Param::Text(&self.page.title()))],
        );

        activity_item("tool-picker", label)
            .border_1()
            .border_color(palette.primary.opacity(TINT_EMPHASIS))
            .bg(palette.primary.opacity(TINT_LIGHT))
            .text_color(palette.primary_ink)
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
            .child(self.render_picker_button(&palette))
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
