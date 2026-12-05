#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity_bar;
mod assets;

use activity_bar::{ActivityBar, AppPage};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui_component::{Root, ThemeMode};
use json_page::JsonPage;
use toolbox_theme::{ActivePalette as _, REM, SANS_FONT};

const WINDOW_WIDTH: f32 = 1280.;
const WINDOW_HEIGHT: f32 = 800.;
const PAGE_PADDING: f32 = 1.5 * REM;

struct ToolboxWindow {
    page: AppPage,
    activity_bar: Entity<ActivityBar>,
    json_page: Entity<JsonPage>,
}

impl ToolboxWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = AppPage::Json;

        Self {
            page,
            activity_bar: cx.new(|_| ActivityBar::new(page)),
            json_page: cx.new(|cx| JsonPage::new(window, cx)),
        }
    }
}

impl Render for ToolboxWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.palette();
        let page = match self.page {
            AppPage::Json => self.json_page.clone(),
        };

        div()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(palette.background)
            .text_color(palette.foreground)
            .font_family(SANS_FONT)
            .child(self.activity_bar.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .p(px(PAGE_PADDING))
                    .child(page),
            )
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(assets::AppAssets)
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                window.set_window_title(&AppPage::Json.title());
                toolbox_theme::apply(ThemeMode::from(window.appearance()), cx);
                let toolbox = cx.new(|cx| ToolboxWindow::new(window, cx));
                cx.new(|cx| Root::new(toolbox, window, cx))
            })
            .expect("the window opens");
            cx.activate(true);
        });
}
