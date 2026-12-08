use std::{collections::HashSet, ops::Range, sync::Arc};

use gpui::{
    AppContext as _, ClickEvent, Context, Entity, HighlightStyle, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, Task,
    UniformListScrollHandle, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
    uniform_list,
};
use gpui_component::{
    Icon, Selectable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use search_page::search_run::{
    self, ContentOptions, SearchMode, SearchRequest, SearchState, ShowsSearch,
};
use toolbox_core::search::SearchGeneration;
use toolbox_i18n::t;
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TEXT_SM, TEXT_XS};

use crate::{
    page::DebuggerPage,
    project_folder::{ProjectFolder, disk_url, project_path, relative_to},
    quick_open::{QuickOpenFile, project_files, quick_open_files},
};

const DIALOG_WIDTH: f32 = 36. * REM;
const DIALOG_TOP: f32 = 6. * REM;
const ROW_HEIGHT: f32 = 2. * REM;
const LIST_MAX_HEIGHT: f32 = 24. * REM;
const LIST_PADDING: f32 = 0.375 * REM;
const ROW_ICON_SIZE: f32 = REM;

const LIBRARIES_SHOWN_KEY: &str = "toolbox.debugger.areQuickOpenLibrariesShown";
/// The folder the page's dependencies are served from, as the toggle names it.
const LIBRARY_FOLDER: &str = "node_modules";

/// A name search keeps folders out with an included glob.
const FILES_ONLY: &str = "*";

/// The project folder's files the page has not loaded, by the name typed.
struct DiskNames {
    project: Option<ProjectFolder>,
    loaded_paths: HashSet<String>,
    urls: Vec<String>,
    search: SearchState,
    generation: Arc<SearchGeneration>,
    _task: Option<Task<()>>,
}

impl DiskNames {
    fn new(project: Option<ProjectFolder>, loaded: &[String]) -> Self {
        Self {
            project,
            loaded_paths: loaded.iter().filter_map(|url| project_path(url)).collect(),
            urls: Vec::new(),
            search: SearchState::default(),
            generation: Arc::default(),
            _task: None,
        }
    }

    fn found_urls(&self) -> Vec<String> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.search
            .files
            .iter()
            .filter_map(|file| relative_to(&project.folder, &file.path))
            .filter(|relative| !self.loaded_paths.contains(relative))
            .map(|relative| disk_url(&project.origin, &relative))
            .collect()
    }
}

/// What Ctrl+P lists: the page's files, the ones visited last first, and the project folder's.
pub(crate) struct QuickOpenList {
    pub urls: Vec<String>,
    pub recent: Vec<String>,
    pub project: Option<ProjectFolder>,
}

/// The files the page loaded, and while a project folder is set the ones on disk the page has not loaded yet,
/// filtered as you type: arrows move, Enter or a click opens, Escape closes.
pub struct QuickOpen {
    page: WeakEntity<DebuggerPage>,
    urls: Vec<String>,
    recent: Vec<String>,
    disk: DiskNames,
    files: Vec<QuickOpenFile>,
    are_libraries_shown: bool,
    has_better_hidden: bool,
    selected: usize,
    input: Entity<InputState>,
    list_scroll: UniformListScrollHandle,
    /// The query is applied once typing pauses: each one walks the project folder.
    typing: Option<Task<()>>,
    _input_changes: Subscription,
}

impl QuickOpen {
    fn new(
        page: WeakEntity<DebuggerPage>,
        list: QuickOpenList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let QuickOpenList {
            urls,
            recent,
            project,
        } = list;
        let input = cx
            .new(|cx| InputState::new(window, cx).placeholder(t("debugger.quickOpen.placeholder")));
        let input_changes = cx.subscribe_in(&input, window, Self::input_changed);
        let mut picker = Self {
            page,
            disk: DiskNames::new(project, &urls),
            urls,
            recent,
            files: Vec::new(),
            are_libraries_shown: cx.store().get::<String>(LIBRARIES_SHOWN_KEY).as_deref()
                == Some("true"),
            has_better_hidden: false,
            selected: 0,
            input,
            list_scroll: UniformListScrollHandle::new(),
            typing: None,
            _input_changes: input_changes,
        };
        picker.refresh(cx);
        picker
    }

    fn input_changed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.typing = Some(cx.spawn(async move |picker, cx| {
                    cx.background_executor()
                        .timer(search_page::SEARCH_DELAY)
                        .await;
                    picker.update(cx, |picker, cx| picker.apply_query(cx)).ok();
                }));
            }
            InputEvent::PressEnter { .. } => {
                if self.typing.is_some() {
                    self.apply_query(cx);
                }
                self.pick(self.selected, window, cx);
            }
            _ => {}
        }
    }

    fn apply_query(&mut self, cx: &mut Context<Self>) {
        self.typing = None;
        self.disk.urls.clear();
        self.refresh(cx);
        let query = self.input.read(cx).value();
        self.search_disk(&query, cx);
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value();
        let urls = self.urls.iter().chain(&self.disk.urls).map(String::as_str);
        if self.are_libraries_shown {
            self.files = quick_open_files(&query, urls, &self.recent);
            self.has_better_hidden = false;
        } else {
            let shown = project_files(&query, urls, &self.recent);
            self.files = shown.files;
            self.has_better_hidden = shown.has_better_hidden;
        }
        self.select(0, cx);
    }

    fn show_libraries(&mut self, are_shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.are_libraries_shown = are_shown;
        cx.save(LIBRARIES_SHOWN_KEY, &are_shown.to_string());
        self.refresh(cx);
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn render_libraries_toggle(&self, cx: &mut Context<Self>) -> Button {
        let are_shown = self.are_libraries_shown;
        Button::new("quick-open-libraries")
            .ghost()
            .xsmall()
            .selected(are_shown)
            .font_family(MONO_FONT)
            .label(LIBRARY_FOLDER)
            .tooltip(t("debugger.quickOpen.includeLibraries"))
            .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                picker.show_libraries(!are_shown, window, cx)
            }))
    }

    fn render_better_hidden(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<gpui::Div>> {
        if !self.has_better_hidden {
            return None;
        }
        let accent = palette.accent;
        Some(
            div()
                .id("quick-open-better-hidden")
                .px(px(REM))
                .py(px(0.5 * REM))
                .border_t_1()
                .border_color(palette.border)
                .text_size(px(TEXT_XS))
                .text_color(palette.muted_foreground)
                .cursor_pointer()
                .hover(move |row| row.bg(accent))
                .child(t("debugger.quickOpen.betterInLibraries"))
                .on_click(cx.listener(|picker, _: &ClickEvent, window, cx| {
                    picker.show_libraries(true, window, cx)
                })),
        )
    }

    fn search_disk(&mut self, query: &str, cx: &mut Context<Self>) {
        let text = query.trim();
        let Some(project) = self.disk.project.as_ref().filter(|_| !text.is_empty()) else {
            self.disk._task = None;
            return;
        };
        let request = SearchRequest {
            text: text.to_owned(),
            mode: SearchMode::All,
            roots: vec![project.folder.clone()],
            filter: FILES_ONLY.to_owned(),
            options: ContentOptions::default(),
        };
        self.disk.search = SearchState::default();
        self.disk._task = Some(search_run::start(request, &self.disk.generation, cx));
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
            .update(cx, |page, cx| page.open_place(&url, None, window, cx))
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
                Icon::new(if self.urls.contains(&file.url) {
                    IconName::FileCode
                } else {
                    IconName::HardDrive
                })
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
                    .child(
                        Input::new(&self.input)
                            .appearance(false)
                            .suffix(self.render_libraries_toggle(cx)),
                    ),
            )
            .child(self.render_list(&palette, cx))
            .children(self.render_better_hidden(&palette, cx))
    }
}

impl ShowsSearch for QuickOpen {
    fn search_state(&mut self) -> &mut SearchState {
        &mut self.disk.search
    }

    fn search_finished(&mut self, cx: &mut Context<Self>) {
        self.disk.urls = self.disk.found_urls();
        self.refresh(cx);
    }
}

impl DebuggerPage {
    /// Ctrl+P, while connected: the files visited last come first.
    pub(crate) fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let urls: Vec<String> = self.sources.keys().cloned().collect();
        let recent = self
            .open_files
            .recent_urls(|url| self.sources.contains_key(url));
        let list = QuickOpenList {
            urls,
            recent,
            project: self.project().cloned(),
        };
        let page = cx.entity().downgrade();
        let picker = cx.new(|cx| QuickOpen::new(page, list, window, cx));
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
