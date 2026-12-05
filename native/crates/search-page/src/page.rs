use std::{path::Path, sync::Arc, time::Duration};

use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ListAlignment, ListState, ParentElement as _, PathPromptOptions, Render, ScrollStrategy,
    Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
    notification::{Notification, NotificationType},
};
use serde::{Deserialize, Serialize};
use toolbox_core::{
    open::{OpenerInfo, Openers},
    preview::Preview,
    search::{FoundFile, SearchGeneration},
};
use toolbox_i18n::{error_text, t};
use toolbox_storage::AppStore as _;
use toolbox_theme::REM;

use crate::{
    rows::{ResultRow, line_width, result_rows},
    search_run::{self, ContentOptions, SearchMode, SearchRequest, SearchState, ShowsSearch},
};

/// The wait after the last key before searching, the web UI's `SEARCH_DELAY_MILLISECONDS`.
const SEARCH_DELAY: Duration = Duration::from_millis(425);

const PAGE_GAP: f32 = REM;
const LIST_OVERDRAW: f32 = 200.;
const PAGE_STEP: usize = 10;

const MODE_KEY: &str = "toolbox.search.mode";
const OPTIONS_KEY: &str = "toolbox.search.options";
const ROOTS_KEY: &str = "toolbox.search.roots";
const TEXT_KEY: &str = "toolbox.search.text";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRoot {
    pub path: String,
    pub is_on: bool,
}

/// The preview of one file: what `read_preview` gave, and the ways to open it.
pub struct LoadedPreview {
    pub path: String,
    pub preview: Result<Preview, String>,
    pub widest_line: Option<usize>,
    pub openers: Vec<OpenerInfo>,
}

pub struct SearchPage {
    pub(crate) input: Entity<InputState>,
    pub(crate) mode: SearchMode,
    pub(crate) options: ContentOptions,
    pub(crate) roots: Vec<SearchRoot>,
    pub(crate) search: SearchState,
    pub(crate) searched_roots: Vec<String>,
    pub(crate) has_query: bool,
    pub(crate) rows: Vec<ResultRow>,
    files_in_rows: usize,
    pub(crate) selected: usize,
    pub(crate) list: ListState,
    pub(crate) loaded: Option<LoadedPreview>,
    pub(crate) preview_scroll: gpui::UniformListScrollHandle,
    pub(crate) openers: Arc<Openers>,
    generation: Arc<SearchGeneration>,
    search_task: Option<Task<()>>,
    debounce: Option<Task<()>>,
    preview_task: Option<Task<()>>,
    _input_changes: Subscription,
}

impl ShowsSearch for SearchPage {
    fn search_state(&mut self) -> &mut SearchState {
        &mut self.search
    }
}

impl SearchPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = cx.store();
        let mode: SearchMode = store.get(MODE_KEY).unwrap_or_default();
        let options = store.get(OPTIONS_KEY).unwrap_or_default();
        let text: String = store.get(TEXT_KEY).unwrap_or_default();
        let roots: Vec<SearchRoot> = store.get(ROOTS_KEY).unwrap_or_else(|| {
            toolbox_core::default_roots()
                .into_iter()
                .map(|path| SearchRoot { path, is_on: true })
                .collect()
        });
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder(mode))
                .default_value(text)
        });
        let input_changes = cx.subscribe(&input, |page, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                page.text_changed(cx);
            }
        });
        input.update(cx, |input, cx| input.focus(window, cx));

        let mut page = Self {
            input,
            mode,
            options,
            roots,
            search: SearchState::default(),
            searched_roots: Vec::new(),
            has_query: false,
            rows: Vec::new(),
            files_in_rows: 0,
            selected: 0,
            list: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW)),
            loaded: None,
            preview_scroll: gpui::UniformListScrollHandle::new(),
            openers: Arc::new(Openers::detect()),
            generation: Arc::new(SearchGeneration::default()),
            search_task: None,
            debounce: None,
            preview_task: None,
            _input_changes: input_changes,
        };
        page.start_search(cx);
        page
    }

    pub(crate) fn text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    pub(crate) fn file(&self) -> Option<&FoundFile> {
        self.rows
            .get(self.selected)
            .and_then(|row| self.search.files.get(row.file_index))
    }

    /// The line the selected row points at: its own, or the file's first match.
    pub(crate) fn line(&self) -> Option<u64> {
        let row = self.rows.get(self.selected)?;
        let file = self.search.files.get(row.file_index)?;

        file.hits
            .get(row.hit_index.unwrap_or(0))
            .map(|hit| hit.line)
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        self.save(TEXT_KEY, &self.text(cx), cx);
        self.debounce = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            page.update(cx, |page, cx| page.start_search(cx)).ok();
        }));
    }

    pub(crate) fn start_search(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.searched_roots = self
            .roots
            .iter()
            .filter(|root| root.is_on)
            .map(|root| root.path.clone())
            .collect();
        self.has_query = !text.trim().is_empty();
        self.search = SearchState::default();
        self.selected = 0;
        self.debounce = None;
        self.search_task = None;
        self.refresh_rows(cx);
        if !self.has_query || self.searched_roots.is_empty() {
            cx.notify();
            return;
        }

        self.search.is_searching = true;
        let request = SearchRequest {
            text,
            mode: self.mode,
            roots: self.searched_roots.clone(),
            filter: String::new(),
            options: self.options,
        };
        self.search_task = Some(search_run::start(request, &self.generation, cx));
        cx.notify();
    }

    /// Keeps the list's measured rows in step with the files streamed in so far.
    pub(crate) fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        let rows = result_rows(&self.search.files);
        let shown = self.list.item_count();
        if rows.len() >= shown && self.rows.len() == shown {
            self.list.splice(shown..shown, rows.len() - shown);
        } else {
            self.list.reset(rows.len());
        }
        self.rows = rows;
        self.files_in_rows = self.search.files.len();
        self.load_preview(cx);
    }

    pub(crate) fn change_mode(
        &mut self,
        mode: SearchMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mode = mode;
        self.save(MODE_KEY, &mode, cx);
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder(mode), window, cx);
            input.focus(window, cx);
        });
        self.start_search(cx);
    }

    pub(crate) fn change_options(&mut self, options: ContentOptions, cx: &mut Context<Self>) {
        self.options = options;
        self.save(OPTIONS_KEY, &options, cx);
        self.start_search(cx);
    }

    pub(crate) fn set_roots(&mut self, roots: Vec<SearchRoot>, cx: &mut Context<Self>) {
        self.roots = roots;
        self.save(ROOTS_KEY, &self.roots.clone(), cx);
        self.start_search(cx);
    }

    pub(crate) fn toggle_root(&mut self, path: &str, cx: &mut Context<Self>) {
        let roots = self
            .roots
            .iter()
            .map(|root| SearchRoot {
                path: root.path.clone(),
                is_on: root.is_on != (root.path == path),
            })
            .collect();
        self.set_roots(roots, cx);
    }

    pub(crate) fn remove_root(&mut self, path: &str, cx: &mut Context<Self>) {
        let roots = self
            .roots
            .iter()
            .filter(|root| root.path != path)
            .cloned()
            .collect();
        self.set_roots(roots, cx);
    }

    pub(crate) fn add_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t("search.roots.pickerTitle").into()),
        });
        cx.spawn_in(window, async move |page, cx| {
            let picked = picked
                .await
                .map_err(|_| "unknown".to_owned())
                .and_then(|result| result.map_err(|_| "unknown".to_owned()));
            page.update_in(cx, |page, window, cx| match picked {
                Ok(Some(paths)) => page.add_picked(
                    paths
                        .first()
                        .map(|path| path.to_string_lossy().into_owned()),
                    cx,
                ),
                Ok(None) => {}
                Err(code) => notify_failure(window, cx, "search.roots.pickerFailed", &code),
            })
            .ok();
        })
        .detach();
    }

    fn add_picked(&mut self, picked: Option<String>, cx: &mut Context<Self>) {
        let Some(path) = picked.filter(|path| !self.roots.iter().any(|root| &root.path == path))
        else {
            return;
        };
        let mut roots = self.roots.clone();
        roots.push(SearchRoot { path, is_on: true });
        self.set_roots(roots, cx);
    }

    pub(crate) fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.rows.len().saturating_sub(1));
        self.list.scroll_to_reveal_item(self.selected);
        self.load_preview(cx);
        self.reveal_line();
        cx.notify();
    }

    /// Centres the preview on the selected line, or goes back to the top for a file found by name.
    fn reveal_line(&self) {
        match self.line() {
            Some(line) => self
                .preview_scroll
                .scroll_to_item_strict(line.saturating_sub(1) as usize, ScrollStrategy::Center),
            None => self.preview_scroll.scroll_to_item(0, ScrollStrategy::Top),
        }
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        self.select(self.selected.saturating_add_signed(step), cx);
    }

    /// Reads the selected file's start off the main thread, and only when the file changes.
    fn load_preview(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.file().map(|file| file.path.clone()) else {
            self.loaded = None;
            self.preview_task = None;
            return;
        };
        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.path == path)
        {
            return;
        }

        let openers = self.openers.for_path(Path::new(&path));
        let read_path = path.clone();
        let reading = cx.background_executor().spawn(async move {
            let preview = toolbox_core::preview::read_preview(Path::new(&read_path))
                .map_err(|_| "read-failed".to_owned());
            let widest_line = match &preview {
                Ok(Preview::Text { lines, .. }) => lines
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, line)| line_width(line))
                    .map(|(index, _)| index),
                _ => None,
            };
            (preview, widest_line)
        });
        self.preview_task = Some(cx.spawn(async move |page, cx| {
            let (preview, widest_line) = reading.await;
            page.update(cx, |page, cx| {
                page.loaded = Some(LoadedPreview {
                    path,
                    preview,
                    widest_line,
                    openers,
                });
                page.reveal_line();
                cx.notify();
            })
            .ok();
        }));
    }

    pub(crate) fn open_with(&self, opener: &OpenerInfo, window: &mut Window, cx: &mut App) {
        let Some(file) = self.file() else { return };
        open_file(&self.openers, opener, &file.path, self.line(), window, cx);
    }

    pub(crate) fn open_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(index, cx);
        let Some(file) = self.file() else { return };
        let path = file.path.clone();
        if let Some(opener) = self.openers.for_path(Path::new(&path)).first() {
            open_file(&self.openers, opener, &path, self.line(), window, cx);
        }
    }

    pub(crate) fn copy_path(&self, window: &mut Window, cx: &mut App) {
        let Some(file) = self.file() else { return };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(file.path.clone()));
        let note = Notification::new()
            .with_type(NotificationType::Success)
            .title(t("search.goToFile.pathCopied"))
            .message(file.path.clone());
        window.push_notification(note, cx);
    }

    fn save(&self, key: &str, value: &impl Serialize, cx: &mut Context<Self>) {
        if let Err(error) = cx.store_mut().set(key, value) {
            eprintln!("saving {key}: {error}");
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let is_plain = !keystroke.modifiers.modified();
        let step = match keystroke.key.as_str() {
            "down" if is_plain => Some(1),
            "up" if is_plain => Some(-1),
            "pagedown" if is_plain => Some(PAGE_STEP as isize),
            "pageup" if is_plain => Some(-(PAGE_STEP as isize)),
            _ => None,
        };
        if let Some(step) = step {
            self.move_selection(step, cx);
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "enter" && is_plain {
            self.open_row(self.selected, window, cx);
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "l" && keystroke.modifiers.control {
            self.input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
            cx.stop_propagation();
        }
    }
}

impl Render for SearchPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.files_in_rows != self.search.files.len() {
            self.refresh_rows(cx);
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .gap(px(PAGE_GAP))
            .capture_key_down(cx.listener(Self::handle_key))
            .child(self.render_bar(window, cx))
            .child(self.render_body(cx))
    }
}

impl SearchPage {
    fn render_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body = div().flex().flex_1().min_h_0().gap(px(PAGE_GAP));
        if !self.has_query {
            return body;
        }

        let body = body.child(self.render_results(cx));
        if self.rows.is_empty() {
            body
        } else {
            body.child(self.render_preview(cx))
        }
    }
}

fn placeholder(mode: SearchMode) -> String {
    t(&format!("search.placeholder.{}", mode.key()))
}

fn open_file(
    openers: &Openers,
    opener: &OpenerInfo,
    path: &str,
    line: Option<u64>,
    window: &mut Window,
    cx: &mut App,
) {
    let label = t(&format!("openers.{}", opener.label_key));
    match openers.open(opener.id, Path::new(path), line) {
        Ok(()) => {
            let note = Notification::new()
                .with_type(NotificationType::Success)
                .title(label)
                .message(path.to_owned());
            window.push_notification(note, cx);
        }
        Err(code) => {
            let note = Notification::new()
                .with_type(NotificationType::Error)
                .title(t("search.goToFile.openFailed"))
                .message(format!("{label}: {}", error_text(&code)));
            window.push_notification(note, cx);
        }
    }
}

fn notify_failure(window: &mut Window, cx: &mut App, title_key: &str, code: &str) {
    let note = Notification::new()
        .with_type(NotificationType::Error)
        .title(t(title_key))
        .message(error_text(code));
    window.push_notification(note, cx);
}
