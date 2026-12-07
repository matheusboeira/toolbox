#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity_bar;
mod assets;
mod picker;
mod update;

use activity_bar::{ActivityBar, AppPage, PickerRequested};
use debugger_page::DebuggerPage;
use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Styled as _, Subscription, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use gpui_component::{Root, ThemeMode};
use json_page::JsonPage;
use search_page::SearchPage;
use toolbox_i18n::{Param, t_with};
use toolbox_theme::{ActivePalette as _, REM, SANS_FONT};

const WINDOW_WIDTH: f32 = 1280.;
const WINDOW_HEIGHT: f32 = 800.;
const PAGE_PADDING: f32 = 1.5 * REM;
const FIRST_PAGE: AppPage = AppPage::Debugger;

pub struct ToolboxWindow {
    page: AppPage,
    focus_handle: FocusHandle,
    activity_bar: Entity<ActivityBar>,
    debugger_page: Option<Entity<DebuggerPage>>,
    search_page: Option<Entity<SearchPage>>,
    json_page: Option<Entity<JsonPage>>,
    _picker_requests: Subscription,
}

impl ToolboxWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let activity_bar = cx.new(|_| ActivityBar::new(FIRST_PAGE));
        let picker_requests = cx.subscribe_in(
            &activity_bar,
            window,
            |toolbox: &mut Self, _, _: &PickerRequested, window, cx: &mut Context<Self>| {
                picker::open_picker(toolbox.page, cx.entity().downgrade(), window, cx);
            },
        );

        Self {
            page: FIRST_PAGE,
            focus_handle: cx.focus_handle(),
            activity_bar,
            debugger_page: None,
            search_page: None,
            json_page: None,
            _picker_requests: picker_requests,
        }
    }

    pub fn show(&mut self, page: AppPage, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        // The page left behind held the focus: without it, Ctrl and a digit would reach no listener.
        window.focus(&self.focus_handle, cx);
        window.set_window_title(&window_title(page));
        if page == AppPage::Debugger {
            let debugger = self.debugger_page(window, cx);
            self.activity_bar
                .update(cx, |bar, cx| bar.set_debugger(debugger, cx));
        }
        self.activity_bar
            .update(cx, |bar, cx| bar.set_page(page, cx));
        cx.notify();
    }

    fn debugger_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<DebuggerPage> {
        self.debugger_page
            .get_or_insert_with(|| cx.new(|cx| DebuggerPage::new(window, cx)))
            .clone()
    }

    /// Each page is built the first time it is shown and kept, so switching back finds it as it was left.
    fn page_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        match self.page {
            AppPage::Debugger => self.debugger_page(window, cx).into(),
            AppPage::Search => self
                .search_page
                .get_or_insert_with(|| cx.new(|cx| SearchPage::new(window, cx)))
                .clone()
                .into(),
            AppPage::Json => self
                .json_page
                .get_or_insert_with(|| cx.new(|cx| JsonPage::new(window, cx)))
                .clone()
                .into(),
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = &event.keystroke.modifiers;
        if !modifiers.control || modifiers.shift || modifiers.alt {
            return;
        }
        let page = event
            .keystroke
            .key
            .parse()
            .ok()
            .and_then(AppPage::from_shortcut_digit);
        if let Some(page) = page {
            self.show(page, window, cx);
            cx.stop_propagation();
        }
    }
}

fn window_title(page: AppPage) -> String {
    t_with("app.windowTitle", &[("page", Param::Text(&page.title()))])
}

impl Render for ToolboxWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let page = self.page_view(window, cx);

        div()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(palette.background)
            .text_color(palette.foreground)
            .font_family(SANS_FONT)
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(Self::handle_key))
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
            cx.set_global(toolbox_storage::Store::open_default());
            let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                toolbox_theme::apply(ThemeMode::from(window.appearance()), cx);
                let toolbox = cx.new(|cx| ToolboxWindow::new(window, cx));
                toolbox.update(cx, |toolbox, cx| toolbox.show(FIRST_PAGE, window, cx));
                update::check_for_update(window, cx);
                cx.new(|cx| Root::new(toolbox, window, cx))
            })
            .expect("the window opens");
            cx.activate(true);
        });
}
