use std::ops::Range;

use gpui::{
    AppContext as _, ClickEvent, Context, Entity, HighlightStyle, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription,
    UniformListScrollHandle, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
    uniform_list,
};
use gpui_component::{
    Icon, WindowExt as _,
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::{
    files::TEXT_XS,
    page::DebuggerPage,
    quick_open::{QuickOpenFile, quick_open_files},
};

const DIALOG_WIDTH: f32 = 36. * REM;
const DIALOG_TOP: f32 = 6. * REM;
const ROW_HEIGHT: f32 = 2. * REM;
const LIST_MAX_HEIGHT: f32 = 24. * REM;
const LIST_PADDING: f32 = 0.375 * REM;
const ROW_ICON_SIZE: f32 = REM;
const TEXT_SM: f32 = 0.875 * REM;

/// The files the page loaded, filtered as you type: arrows move, Enter or a click opens, Escape closes.
/// shortcut: only the loaded files, where the web UI adds the project folder's; add them with the project folder.
pub struct QuickOpen {
    page: WeakEntity<DebuggerPage>,
    urls: Vec<String>,
    recent: Vec<String>,
    files: Vec<QuickOpenFile>,
    selected: usize,
    input: Entity<InputState>,
    list_scroll: UniformListScrollHandle,
    _input_changes: Subscription,
}

impl QuickOpen {
    fn new(
        page: WeakEntity<DebuggerPage>,
        urls: Vec<String>,
        recent: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx
            .new(|cx| InputState::new(window, cx).placeholder(t("debugger.quickOpen.placeholder")));
        let input_changes = cx.subscribe_in(&input, window, Self::input_changed);
        let files = quick_open_files("", urls.iter().map(String::as_str), &recent);
        Self {
            page,
            urls,
            recent,
            files,
            selected: 0,
            input,
            list_scroll: UniformListScrollHandle::new(),
            _input_changes: input_changes,
        }
    }

    fn input_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let query = input.read(cx).value();
                self.files =
                    quick_open_files(&query, self.urls.iter().map(String::as_str), &self.recent);
                self.select(0, cx);
            }
            InputEvent::PressEnter { .. } => self.pick(self.selected, window, cx),
            _ => {}
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        self.list_scroll
            .scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.files.len().max(1);
        let index = match event.keystroke.key.as_str() {
            "down" => (self.selected + 1) % count,
            "up" => (self.selected + count - 1) % count,
            _ => return,
        };
        cx.stop_propagation();
        self.select(index, cx);
    }

    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = self.files.get(index).map(|file| file.url.clone()) else {
            return;
        };
        self.page
            .update(cx, |page, cx| page.open_source(&url, None, cx))
            .ok();
        window.close_dialog(cx);
    }

    fn render_list(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        if self.files.is_empty() {
            return div()
                .p(px(REM))
                .text_color(palette.muted_foreground)
                .child(t("debugger.quickOpen.empty"))
                .into_any_element();
        }
        let height =
            (self.files.len() as f32 * ROW_HEIGHT + 2. * LIST_PADDING).min(LIST_MAX_HEIGHT);
        uniform_list(
            "quick-open-files",
            self.files.len(),
            cx.processor(|picker, range: Range<usize>, _window, cx| {
                let palette = *cx.palette();
                range
                    .map(|index| picker.render_row(index, &palette, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.list_scroll)
        .h(px(height))
        .p(px(LIST_PADDING))
        .into_any_element()
    }

    fn render_row(
        &self,
        index: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let file = &self.files[index];
        let is_selected = index == self.selected;
        let highlights = file.ranges.iter().map(|range| {
            let style = HighlightStyle {
                background_color: Some(palette.match_hit),
                ..Default::default()
            };
            (range.clone(), style)
        });
        let name = StyledText::new(file.name.clone()).with_highlights(highlights);
        let folder: SharedString = file.folder.clone().into();
        let accent = palette.accent;
        div()
            .id(("quick-open-file", index))
            .flex()
            .items_center()
            .gap(px(0.5 * REM))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(0.5 * REM))
            .rounded(px(0.375 * REM))
            .cursor_pointer()
            .when(is_selected, |row| row.bg(palette.selected))
            .when(!is_selected, |row| row.hover(move |row| row.bg(accent)))
            .when(!folder.is_empty(), |row| {
                let folder = folder.clone();
                row.tooltip(move |window, cx| Tooltip::new(folder.clone()).build(window, cx))
            })
            .on_click(
                cx.listener(move |picker, _: &ClickEvent, window, cx| {
                    picker.pick(index, window, cx)
                }),
            )
            .child(
                Icon::new(IconName::FileCode)
                    .size(px(ROW_ICON_SIZE))
                    .text_color(palette.muted_foreground),
            )
            .child(div().flex_shrink_0().whitespace_nowrap().child(name))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(TEXT_XS))
                    .text_color(palette.muted_foreground)
                    .child(folder),
            )
    }
}

impl Render for QuickOpen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        div()
            .flex()
            .flex_col()
            .text_size(px(TEXT_SM))
            .capture_key_down(cx.listener(Self::handle_key))
            .child(
                div()
                    .p(px(0.5 * REM))
                    .border_b_1()
                    .border_color(palette.border)
                    .child(Input::new(&self.input).appearance(false)),
            )
            .child(self.render_list(&palette, cx))
    }
}

impl DebuggerPage {
    /// Ctrl+P, while connected: the files visited last come first.
    pub(crate) fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let urls: Vec<String> = self.sources.keys().cloned().collect();
        let recent = self
            .open_files
            .recent_urls(|url| self.sources.contains_key(url));
        let page = cx.entity().downgrade();
        let picker = cx.new(|cx| QuickOpen::new(page, urls, recent, window, cx));
        let input = picker.read(cx).input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(DIALOG_WIDTH))
                .margin_top(px(DIALOG_TOP))
                .p_0()
                .close_button(false)
                .child(picker.clone())
        });
        input.update(cx, |input, cx| input.focus(window, cx));
    }
}
