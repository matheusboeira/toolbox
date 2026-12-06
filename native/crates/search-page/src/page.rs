use std::{collections::HashSet, path::Path, sync::Arc, time::Duration};

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ListAlignment, ListState, ParentElement as _, PathPromptOptions,
    Render, ScrollStrategy, Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::{
    WindowExt as _,
    input::{IndentInline, InputEvent, InputState, MoveRight},
    notification::{Notification, NotificationType},
};
use serde::{Deserialize, Serialize};
use toolbox_core::{
    editors::{PREFERRED_EDITOR_KEY, missing_editors, preferring},
    open::{OpenerInfo, Openers},
    preview::Preview,
    search::{FoundFile, SearchGeneration},
};
use toolbox_i18n::{error_text, t};
use toolbox_storage::AppStore as _;
use toolbox_theme::REM;

use crate::{
    favorites::{FAVORITES_KEY, FavoriteFile, toggle_favorite},
    find::FindState,
    recent::{RECENT_KEY, RecentSearch, remember_search},
    rows::{ResultRow, folder_of, line_width, result_rows},
    scope::{FileScope, SCOPE_KEY, ScopeFields},
    search_run::{self, ContentOptions, SearchMode, SearchRequest, SearchState, ShowsSearch},
    split::stored_split,
    syntax::{LineColors, color_lines, syntax_for},
};

/// The wait after the last key before searching, the web UI's `SEARCH_DELAY_MILLISECONDS`.
const SEARCH_DELAY: Duration = Duration::from_millis(425);

const PAGE_GAP: f32 = REM;
const LIST_OVERDRAW: f32 = 200.;
const PAGE_STEP: usize = 10;
const SUGGESTION_STEPS: [(&str, isize); 4] = [
    ("down", 1),
    ("up", -1),
    ("pagedown", PAGE_STEP as isize),
    ("pageup", -(PAGE_STEP as isize)),
];

const MODE_KEY: &str = "toolbox.search.mode";
const OPTIONS_KEY: &str = "toolbox.search.options";
const ROOTS_KEY: &str = "toolbox.search.roots";
const TEXT_KEY: &str = "toolbox.search.text";
const SPLIT_KEY: &str = "toolbox.search.split";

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
    pub colors: Vec<LineColors>,
    pub openers: Vec<OpenerInfo>,
    pub missing_editors: Vec<OpenerInfo>,
}

pub struct SearchPage {
    pub(crate) input: Entity<InputState>,
    pub(crate) mode: SearchMode,
    pub(crate) options: ContentOptions,
    pub(crate) roots: Vec<SearchRoot>,
    pub(crate) search: SearchState,
    pub(crate) searched_roots: Vec<String>,
    pub(crate) is_showing_results: bool,
    pub(crate) rows: Vec<ResultRow>,
    files_in_rows: usize,
    pub(crate) selected: usize,
    pub(crate) list: ListState,
    pub(crate) loaded: Option<LoadedPreview>,
    pub(crate) preview_scroll: gpui::UniformListScrollHandle,
    pub(crate) split: f32,
    pub(crate) split_focus: FocusHandle,
    /// Clicking the page where nothing takes focus focuses it, so its shortcuts keep working.
    page_focus: FocusHandle,
    pub(crate) find: Option<FindState>,
    pub(crate) scope: FileScope,
    pub(crate) scope_fields: ScopeFields,
    pub(crate) is_scope_shown: bool,
    pub(crate) recent: Vec<RecentSearch>,
    pub(crate) favorites: Vec<FavoriteFile>,
    /// A favorite picked from the start screen, shown alone in place of a search.
    pub(crate) viewed: Option<FavoriteFile>,
    searched_text: String,
    pub(crate) is_suggestions_open: bool,
    /// The list row Enter picks, counting the favorites first.
    pub(crate) highlighted: Option<usize>,
    /// The favorite paths found on disk when the list last opened.
    pub(crate) existing: Option<HashSet<String>>,
    pub(crate) existing_task: Option<Task<()>>,
    pub(crate) openers: Arc<Openers>,
    pub(crate) preferred_editor: Option<String>,
    generation: Arc<SearchGeneration>,
    search_task: Option<Task<()>>,
    debounce: Option<Task<()>>,
    /// The file being read for the preview, so a refresh while it loads does not start it over.
    preview_task: Option<(String, Task<()>)>,
    _input_changes: Subscription,
}

impl ShowsSearch for SearchPage {
    fn search_state(&mut self) -> &mut SearchState {
        &mut self.search
    }

    fn search_finished(&mut self, cx: &mut Context<Self>) {
        let finished = self.searched_text.trim();
        if finished.is_empty() || self.search.files.is_empty() {
            return;
        }
        self.recent = remember_search(&self.recent, RecentSearch::new(finished, self.mode));
        self.save(RECENT_KEY, &self.recent, cx);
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
        let scope: FileScope = store.get(SCOPE_KEY).unwrap_or_default();
        let recent = store.get(RECENT_KEY).unwrap_or_default();
        let favorites = store.get(FAVORITES_KEY).unwrap_or_default();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder(mode))
                .default_value(text)
        });
        let input_changes = cx.subscribe(&input, |page, _, event: &InputEvent, cx| match event {
            InputEvent::Change => page.text_changed(cx),
            InputEvent::Blur => page.close_suggestions(cx),
            _ => {}
        });
        input.update(cx, |input, cx| input.focus(window, cx));

        let mut page = Self {
            input,
            mode,
            options,
            roots,
            search: SearchState::default(),
            searched_roots: Vec::new(),
            is_showing_results: false,
            rows: Vec::new(),
            files_in_rows: 0,
            selected: 0,
            list: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW)),
            loaded: None,
            preview_scroll: gpui::UniformListScrollHandle::new(),
            split: stored_split(cx.store().get(SPLIT_KEY)),
            split_focus: cx.focus_handle(),
            page_focus: cx.focus_handle(),
            find: None,
            scope_fields: ScopeFields::new(&scope, window, cx, Self::scope_changed),
            is_scope_shown: scope.is_scoped(),
            scope,
            recent,
            favorites,
            viewed: None,
            searched_text: String::new(),
            is_suggestions_open: false,
            highlighted: None,
            existing: None,
            existing_task: None,
            openers: Arc::new(Openers::detect()),
            preferred_editor: cx.store().get(PREFERRED_EDITOR_KEY),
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
        self.highlighted = None;
        self.search_after_typing(cx);
    }

    pub(crate) fn search_after_typing(&mut self, cx: &mut Context<Self>) {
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
        self.is_showing_results = !text.trim().is_empty();
        self.viewed = None;
        self.search = SearchState::default();
        self.selected = 0;
        self.debounce = None;
        self.search_task = None;
        self.refresh_rows(cx);
        if !self.is_showing_results || self.searched_roots.is_empty() {
            self.generation.start();
            cx.notify();
            return;
        }

        self.search.is_searching = true;
        self.searched_text = text.clone();
        let request = SearchRequest {
            text,
            mode: self.mode,
            roots: self.searched_roots.clone(),
            filter: self.scope.filter(),
            options: self.options,
        };
        self.search_task = Some(search_run::start(request, &self.generation, cx));
        cx.notify();
    }

    pub(crate) fn view_favorite(
        &mut self,
        favorite: &FavoriteFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.generation.start();
        self.search_task = None;
        self.debounce = None;
        self.viewed = Some(favorite.clone());
        self.searched_roots = vec![folder_of(&favorite.path).to_owned()];
        self.is_showing_results = true;
        self.search = SearchState {
            files: vec![favorite.as_found()],
            ..SearchState::default()
        };
        self.selected = 0;
        self.refresh_rows(cx);
        self.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn open_favorite(&self, favorite: &FavoriteFile, window: &mut Window, cx: &mut App) {
        if let Some(opener) = self.openers_for(&favorite.path).first() {
            open_file(&self.openers, opener, &favorite.path, None, window, cx);
        }
    }

    pub(crate) fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.file() else { return };
        self.favorites = toggle_favorite(&self.favorites, &file.path, &file.name);
        self.save(FAVORITES_KEY, &self.favorites, cx);
        cx.notify();
    }

    pub(crate) fn pick_recent(
        &mut self,
        search: &RecentSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input.update(cx, |input, cx| {
            input.set_value(search.text.clone(), window, cx)
        });
        self.save(TEXT_KEY, &search.text, cx);
        self.change_mode(search.mode, window, cx);
    }

    /// Tab reaches the page as the field's action, before any key listener.
    fn take_ghost_on_tab(&mut self, _: &IndentInline, window: &mut Window, cx: &mut Context<Self>) {
        let ghost = self
            .ghost_search(cx)
            .filter(|_| self.input.focus_handle(cx).is_focused(window));
        self.take_ghost(ghost, window, cx);
    }

    fn take_ghost_on_right(&mut self, _: &MoveRight, window: &mut Window, cx: &mut Context<Self>) {
        let is_at_end = self.input.read(cx).cursor() == self.text(cx).len();
        let ghost = self
            .ghost_search(cx)
            .filter(|_| is_at_end && self.input.focus_handle(cx).is_focused(window));
        self.take_ghost(ghost, window, cx);
    }

    /// A capture listener lets the action go on unless it stops it.
    fn take_ghost(
        &mut self,
        ghost: Option<RecentSearch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ghost) = ghost else { return };
        self.pick_search_from_list(&ghost, window, cx);
        cx.stop_propagation();
    }

    /// ↓ in the empty field opens the list, and the open list takes the keys that move through it.
    fn take_suggestion_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let keystroke = &event.keystroke;
        let text = self.text(cx);
        if !self.is_suggesting(cx) {
            let opens_history = keystroke.key == "down" && text.is_empty();
            if opens_history {
                self.open_history(cx);
            }
            return opens_history;
        }

        let step = SUGGESTION_STEPS
            .iter()
            .find(|(key, _)| *key == keystroke.key)
            .map(|(_, step)| *step);
        let is_in_list = self.highlighted.is_some() || step.is_some() || keystroke.key == "escape";
        if !is_in_list {
            return false;
        }
        match keystroke.key.as_str() {
            "escape" => self.close_suggestions(cx),
            "enter" => return self.pick_highlighted(keystroke.modifiers.control, window, cx),
            _ => match step {
                Some(step) => self.move_highlight(step, cx),
                None => return false,
            },
        }
        true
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
    pub(crate) fn reveal_line(&self) {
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
        let is_loaded = self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.path == path);
        let is_loading = self
            .preview_task
            .as_ref()
            .is_some_and(|(loading, _)| *loading == path);
        if is_loaded || is_loading {
            return;
        }

        let openers = self.openers_for(&path);
        let missing_editors = missing_editors(&openers);
        let read_path = path.clone();
        let reading = cx.background_executor().spawn(async move {
            let preview = toolbox_core::preview::read_preview(Path::new(&read_path))
                .map_err(|_| "read-failed".to_owned());
            let (widest_line, colors) = match &preview {
                Ok(Preview::Text { lines, .. }) => (
                    lines
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, line)| line_width(line))
                        .map(|(index, _)| index),
                    syntax_for(&read_path)
                        .map(|syntax| color_lines(syntax, lines))
                        .unwrap_or_default(),
                ),
                _ => (None, Vec::new()),
            };
            (preview, widest_line, colors)
        });
        let loading = path.clone();
        let task = cx.spawn(async move |page, cx| {
            let (preview, widest_line, colors) = reading.await;
            page.update(cx, |page, cx| {
                page.preview_task = None;
                page.loaded = Some(LoadedPreview {
                    path,
                    preview,
                    widest_line,
                    colors,
                    openers,
                    missing_editors,
                });
                page.reveal_line();
                page.refresh_find(cx);
                cx.notify();
            })
            .ok();
        });
        self.preview_task = Some((loading, task));
    }

    fn openers_for(&self, path: &str) -> Vec<OpenerInfo> {
        preferring(
            self.openers.for_path(Path::new(path)),
            self.preferred_editor.as_deref(),
        )
    }

    /// Picking an editor makes it the one files open in first, here and in the Debugger.
    pub(crate) fn open_with(
        &mut self,
        opener: &OpenerInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.file().map(|file| file.path.clone()) else {
            return;
        };
        if opener.is_editor && self.preferred_editor.as_deref() != Some(opener.id) {
            self.preferred_editor = Some(opener.id.to_owned());
            self.save(PREFERRED_EDITOR_KEY, &opener.id, cx);
            let openers = self.openers_for(&path);
            if let Some(loaded) = self.loaded.as_mut().filter(|loaded| loaded.path == path) {
                loaded.openers = openers;
            }
            cx.notify();
        }
        open_file(&self.openers, opener, &path, self.line(), window, cx);
    }

    pub(crate) fn open_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(index, cx);
        let Some(file) = self.file() else { return };
        let path = file.path.clone();
        if let Some(opener) = self.openers_for(&path).first() {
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

    pub(crate) fn save_split(&self, cx: &mut Context<Self>) {
        self.save(SPLIT_KEY, &self.split, cx);
    }

    pub(crate) fn save(&self, key: &str, value: &impl Serialize, cx: &mut Context<Self>) {
        if let Err(error) = cx.store_mut().set(key, value) {
            eprintln!("saving {key}: {error}");
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let is_plain = !keystroke.modifiers.modified();
        if keystroke.key == "f" && keystroke.modifiers.control && !keystroke.modifiers.shift {
            self.open_find(window, cx);
            cx.stop_propagation();
            return;
        }
        let is_in_find = self
            .find
            .as_ref()
            .is_some_and(|find| find.input.focus_handle(cx).is_focused(window));
        if is_in_find {
            if keystroke.key == "escape" {
                self.close_find(cx);
                self.input.update(cx, |input, cx| input.focus(window, cx));
                cx.stop_propagation();
            }
            return;
        }
        if self.take_suggestion_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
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
            .track_focus(&self.page_focus)
            .capture_key_down(cx.listener(Self::handle_key))
            .capture_action(cx.listener(Self::take_ghost_on_tab))
            .capture_action(cx.listener(Self::take_ghost_on_right))
            .child(self.render_bar(window, cx))
            .child(self.render_body(window, cx))
    }
}

fn placeholder(mode: SearchMode) -> String {
    t(&format!("search.placeholder.{}", mode.key()))
}

pub fn open_file(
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
