use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use gpui::{
    App, AppContext as _, Context, Div, DragMoveEvent, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, ListAlignment, ListState,
    MouseButton, MouseDownEvent, ParentElement as _, Render, Styled as _, Subscription, Task,
    UniformListScrollHandle, Window, div, px,
};
use gpui_component::input::{InputEvent, InputState};
use search_page::{FindState, syntax::LineColors};
use toolbox_core::{
    debugger::{Browser, Profile},
    open::Openers,
};
use toolbox_i18n::t;
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, REM};

use crate::{
    breakpoints::{BREAKPOINTS_ACTIVE_KEY, BREAKPOINTS_KEY, Breakpoint, RuleEditing},
    code_search::CodeSearch,
    code_selection::CodeSelection,
    column_handles::ColumnDrag,
    column_widths::{CODE_MIN_WIDTH, ColumnSide, stored_width},
    console::Console,
    debug_list::{DebugItem, LIST_OVERDRAW},
    file_editor::FileEditor,
    file_rows::COLLAPSED_FOLDERS_KEY,
    files::{FILES_PANEL_KEY, FilesPanel},
    inspect::{CLOSED_SECTIONS_KEY, Inspection, ScopeRef},
    line_edits::LineEdits,
    mocks::Mocks,
    network::Network,
    open_files::{OpenFiles, Place},
    project_folder::{PROJECT_FOLDERS_KEY, ProjectFolder},
    protocol::{LAST_ORIGIN_KEY, Reply},
    scripts::{LoadedScript, Source},
    session::{self, Link},
    side_tabs::{SIDE_TAB_KEY, SideTab},
    stepping::{PauseReason, Step, StepStart},
    variables::WATCHES_KEY,
};

const BROWSER_KEY: &str = "toolbox.debugger.browser";
const PAGE_GAP: f32 = REM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Clone, Debug)]
pub struct TargetTab {
    pub target_id: String,
    pub title: String,
    pub url: String,
}

/// A call frame of the pause, at its original line when the script has a map.
#[derive(Clone, Debug)]
pub struct Frame {
    pub call_frame_id: String,
    pub name: String,
    pub script_id: String,
    pub source_url: String,
    pub line: u32,
    pub scopes: Vec<ScopeRef>,
}

pub struct DebuggerPage {
    pub(crate) browser: Browser,
    pub(crate) status: Status,
    pub(crate) connecting: Option<Task<()>>,
    pub(crate) link: Option<Link>,
    pub(crate) pending: HashMap<u64, Reply>,
    pub(crate) tabs: Vec<TargetTab>,
    pub(crate) tab_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) scripts: HashMap<String, LoadedScript>,
    pub(crate) sources: BTreeMap<String, Source>,
    /// Files read from the project folder that the page has not loaded.
    pub(crate) disk_sources: BTreeMap<String, Source>,
    pub(crate) project_folders: Vec<ProjectFolder>,
    pub(crate) colors: HashMap<String, Vec<LineColors>>,
    pub(crate) coloring: Option<(String, Task<()>)>,
    pub(crate) breakpoints: Vec<Breakpoint>,
    pub(crate) placed: HashMap<String, String>,
    pub(crate) placing: HashSet<String>,
    /// Placements on the way for a breakpoint removed or changed meanwhile: taken back when placed.
    pub(crate) outdated_placing: HashSet<String>,
    pub(crate) frames: Option<Vec<Frame>>,
    pub(crate) are_breakpoints_active: bool,
    pub(crate) rule_editing: Option<RuleEditing>,
    pub(crate) rule_input: Entity<InputState>,
    pub(crate) is_confirming_remove_all: bool,
    pub(crate) is_watch_input_shown: bool,
    pub(crate) inspection: Inspection,
    pub(crate) console: Console,
    pub(crate) network: Network,
    pub(crate) mocks: Mocks,
    pub(crate) line_edits: LineEdits,
    pub(crate) file_editor: Option<FileEditor>,
    pub(crate) code_find: Option<FindState>,
    pub(crate) menu_line: usize,
    pub(crate) code_selection: Option<CodeSelection>,
    pub(crate) is_editing_on: bool,
    pub(crate) restore_confirm: Option<crate::edited_files_panel::RestoreTarget>,
    pub(crate) hover_task: Option<Task<()>>,
    pub(crate) is_hover_kept: bool,
    pub(crate) hover_generation: usize,
    pub(crate) side_tab: SideTab,
    pub(crate) value_input: Entity<InputState>,
    pub(crate) watches: Vec<String>,
    pub(crate) watch_input: Entity<InputState>,
    pub(crate) closed_sections: HashSet<String>,
    pub(crate) is_library_frames_shown: bool,
    pub(crate) pause_reason: PauseReason,
    pub(crate) last_step: Option<Step>,
    pub(crate) step_start: Option<StepStart>,
    pub(crate) open_files: OpenFiles,
    pub(crate) shown_reveals: u32,
    pub(crate) file_filter: Entity<InputState>,
    pub(crate) files_panel: Option<FilesPanel>,
    pub(crate) last_files_panel: FilesPanel,
    pub(crate) files_width: f32,
    pub(crate) sidebar_width: f32,
    pub(crate) dragged_column: Option<ColumnSide>,
    pub(crate) debug_list: ListState,
    pub(crate) debug_list_keys: Vec<String>,
    pub(crate) debug_items: Rc<Vec<DebugItem>>,
    /// The apps that open files, found off the main thread when the page opens.
    pub(crate) openers: Option<Arc<Openers>>,
    pub(crate) code_search: CodeSearch,
    pub(crate) collapsed_folders: HashSet<String>,
    pub(crate) is_internal_shown: bool,
    pub(crate) code_scroll: UniformListScrollHandle,
    pub(crate) files_scroll: UniformListScrollHandle,
    pub(crate) page_focus: FocusHandle,
    _filter_changes: Subscription,
    _watch_entries: Subscription,
    _rule_entries: Subscription,
    _value_entries: Subscription,
}

pub(crate) fn browser_key(browser: Browser) -> &'static str {
    match browser {
        Browser::Edge => "edge",
        Browser::Chrome => "chrome",
    }
}

impl DebuggerPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let file_filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.files.filter")));
        let filter_changes = cx.subscribe(&file_filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let watch_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("debugger.watch.add")));
        let watch_entries = cx.subscribe_in(&watch_input, window, Self::watch_input_changed);
        let rule_input = cx.new(|cx| InputState::new(window, cx));
        let rule_entries = cx.subscribe_in(&rule_input, window, Self::rule_input_changed);
        let value_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t("debugger.variables.editPlaceholder"))
        });
        let value_entries = cx.subscribe_in(&value_input, window, Self::value_input_changed);
        let console = Console::new(window, cx);
        let network = Network::new(window, cx);
        let mocks = Mocks::new(window, cx);
        let code_search = CodeSearch::new(window, cx);
        let side_tab: Option<String> = cx.store().get(SIDE_TAB_KEY);
        let stored_panel: Option<String> = cx.store().get(FILES_PANEL_KEY);
        let files_panel = FilesPanel::stored(stored_panel.as_deref());
        let files_width: Option<String> = cx.store().get(ColumnSide::Start.key());
        let sidebar_width: Option<String> = cx.store().get(ColumnSide::End.key());
        let are_active: Option<String> = cx.store().get(BREAKPOINTS_ACTIVE_KEY);
        let stored_browser: Option<String> = cx.store().get(BROWSER_KEY);
        let collapsed: Vec<String> = cx.store().get(COLLAPSED_FOLDERS_KEY).unwrap_or_default();
        let closed_sections: Vec<String> = cx.store().get(CLOSED_SECTIONS_KEY).unwrap_or_default();

        search_page::syntax::register_tsx_highlights();
        cx.spawn(async move |page, cx| {
            let openers = cx
                .background_executor()
                .spawn(async { Openers::detect() })
                .await;
            page.update(cx, |page, cx| {
                page.openers = Some(Arc::new(openers));
                cx.notify();
            })
            .ok();
        })
        .detach();

        Self {
            browser: match stored_browser.as_deref() {
                Some("chrome") => Browser::Chrome,
                _ => Browser::Edge,
            },
            status: Status::Disconnected,
            connecting: None,
            link: None,
            pending: HashMap::new(),
            tabs: Vec::new(),
            tab_id: None,
            session_id: None,
            scripts: HashMap::new(),
            sources: BTreeMap::new(),
            disk_sources: BTreeMap::new(),
            project_folders: cx.store().get(PROJECT_FOLDERS_KEY).unwrap_or_default(),
            colors: HashMap::new(),
            coloring: None,
            breakpoints: cx.store().get(BREAKPOINTS_KEY).unwrap_or_default(),
            placed: HashMap::new(),
            placing: HashSet::new(),
            outdated_placing: HashSet::new(),
            frames: None,
            are_breakpoints_active: are_active.as_deref() != Some("false"),
            rule_editing: None,
            rule_input,
            is_confirming_remove_all: false,
            is_watch_input_shown: false,
            inspection: Inspection::default(),
            console,
            network,
            mocks,
            line_edits: LineEdits::default(),
            file_editor: None,
            code_find: None,
            menu_line: 0,
            code_selection: None,
            is_editing_on: crate::page_edits::stored_is_editing_on(cx),
            restore_confirm: None,
            hover_task: None,
            is_hover_kept: false,
            hover_generation: 0,
            side_tab: SideTab::from_key(side_tab.as_deref().unwrap_or_default()),
            value_input,
            watches: cx.store().get(WATCHES_KEY).unwrap_or_default(),
            watch_input,
            closed_sections: closed_sections.into_iter().collect(),
            is_library_frames_shown: false,
            pause_reason: PauseReason::Pause,
            last_step: None,
            step_start: None,
            open_files: OpenFiles::default(),
            shown_reveals: 0,
            file_filter,
            files_panel,
            last_files_panel: files_panel.unwrap_or(FilesPanel::Files),
            files_width: stored_width(files_width.as_deref(), ColumnSide::Start),
            sidebar_width: stored_width(sidebar_width.as_deref(), ColumnSide::End),
            dragged_column: None,
            debug_list: ListState::new(0, ListAlignment::Top, px(LIST_OVERDRAW)),
            debug_list_keys: Vec::new(),
            debug_items: Rc::default(),
            openers: None,
            code_search,
            collapsed_folders: collapsed.into_iter().collect(),
            is_internal_shown: false,
            code_scroll: UniformListScrollHandle::new(),
            files_scroll: UniformListScrollHandle::new(),
            page_focus: cx.focus_handle(),
            _filter_changes: filter_changes,
            _watch_entries: watch_entries,
            _rule_entries: rule_entries,
            _value_entries: value_entries,
        }
    }

    fn watch_input_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).value().to_string();
        match event {
            InputEvent::PressEnter { .. } => {
                self.add_watch(&text, cx);
                self.hide_watch_input(window, cx);
            }
            InputEvent::Blur if text.trim().is_empty() => self.hide_watch_input(window, cx),
            _ => {}
        }
    }

    pub(crate) fn change_browser(&mut self, browser: Browser, cx: &mut Context<Self>) {
        self.browser = browser;
        cx.save(BROWSER_KEY, &browser_key(browser));
        cx.notify();
    }

    /// The tab debugged last is opened again, when it was a web address.
    pub(crate) fn connect(
        &mut self,
        profile: Profile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last_origin: Option<String> = cx.store().get(LAST_ORIGIN_KEY);
        let url =
            last_origin.filter(|url| url.starts_with("http://") || url.starts_with("https://"));
        self.status = Status::Connecting;
        self.connecting = Some(session::open(self.browser, profile, url, window, cx));
        cx.notify();
    }

    pub(crate) fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.closed(cx);
    }

    pub(crate) fn is_paused(&self) -> bool {
        self.frames.is_some()
    }

    pub(crate) fn show(&mut self, open_files: OpenFiles, cx: &mut Context<Self>) {
        let url_of = |files: &OpenFiles| files.current.as_ref().map(|place| place.url.clone());
        let is_other_file = url_of(&self.open_files) != url_of(&open_files);
        self.open_files = open_files;
        if is_other_file {
            self.follow_in_files(cx);
            self.refresh_code_find(cx);
        }
        cx.notify();
    }

    pub(crate) fn open_source(&mut self, url: &str, line: Option<u32>, cx: &mut Context<Self>) {
        let place = Place {
            url: url.to_owned(),
            line,
        };
        self.show(self.open_files.visit(place), cx);
    }

    /// F5 and F11 are the debugger's here, as in the browser's own tools.
    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "p" && keystroke.modifiers.control && self.status == Status::Connected {
            self.open_quick_open(window, cx);
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "f" && keystroke.modifiers.control && self.status == Status::Connected {
            self.handle_find_key(keystroke.modifiers.shift, window, cx);
            return;
        }
        if keystroke.key == "escape" && self.is_code_find_focused(window, cx) {
            self.close_code_find(cx);
            window.focus(&self.page_focus, cx);
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "b" && keystroke.modifiers.control && self.status == Status::Connected {
            self.toggle_last_files_panel(cx);
            cx.stop_propagation();
            return;
        }
        let is_copy = keystroke.key == "c" && keystroke.modifiers.control;
        if is_copy && self.page_focus.is_focused(window) && self.copy_selection(cx) {
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "f8" && keystroke.modifiers.control {
            self.activate_breakpoints(!self.are_breakpoints_active, cx);
            cx.stop_propagation();
            return;
        }
        if let Some(step) = step_of(keystroke) {
            self.step(step);
            cx.stop_propagation();
            return;
        }
        let Some(open_files) = self.navigation_of(keystroke) else {
            return;
        };
        self.show(open_files, cx);
        cx.stop_propagation();
    }

    /// Ctrl+F finds in the code shown, Ctrl+Shift+F in all the code. The file editor keeps Ctrl+F for its own find.
    fn handle_find_key(&mut self, is_shift: bool, window: &mut Window, cx: &mut Context<Self>) {
        if is_shift {
            self.focus_files_panel(FilesPanel::Search, window, cx);
            cx.stop_propagation();
            return;
        }
        let is_in_editor = self
            .file_editor
            .as_ref()
            .is_some_and(|editor| editor.state.focus_handle(cx).contains_focused(window, cx));
        if is_in_editor || self.shown_source().is_none() {
            return;
        }
        self.open_code_find(window, cx);
        cx.stop_propagation();
    }

    fn is_code_find_focused(&self, window: &Window, cx: &App) -> bool {
        self.code_find
            .as_ref()
            .is_some_and(|find| find.is_focused(window, cx))
    }

    fn navigation_of(&self, keystroke: &Keystroke) -> Option<OpenFiles> {
        let modifiers = &keystroke.modifiers;
        match (keystroke.key.as_str(), modifiers.alt, modifiers.control) {
            ("left", true, false) => Some(self.open_files.go_back()),
            ("right", true, false) => Some(self.open_files.go_forward()),
            ("w", false, true) => {
                let place = self.open_files.current.as_ref()?;
                Some(self.open_files.close(&place.url))
            }
            _ => None,
        }
    }
}

impl DebuggerPage {
    /// The side columns give way down to their minimum before the code goes under its own.
    fn render_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let files = self.files_panel.map(|panel| {
            [
                self.render_files(panel, window, cx).into_any_element(),
                self.render_column_handle(ColumnSide::Start, &palette, cx)
                    .into_any_element(),
            ]
        });
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .on_drag_move(
                cx.listener(|page, event: &DragMoveEvent<ColumnDrag>, _, cx| {
                    page.drag_column(event, cx)
                }),
            )
            .on_drop(cx.listener(|page, _: &ColumnDrag, _, cx| page.finish_column_drag(cx)))
            .children(files.into_iter().flatten())
            .child(
                self.render_code(cx)
                    .min_w(px(CODE_MIN_WIDTH))
                    .flex_shrink_0(),
            )
            .child(self.render_column_handle(ColumnSide::End, &palette, cx))
            .child(self.render_sidebar(cx))
    }
}

fn step_of(keystroke: &Keystroke) -> Option<Step> {
    match (keystroke.key.as_str(), keystroke.modifiers.shift) {
        ("f5", false) => Some(Step::Resume),
        ("f10", false) => Some(Step::Over),
        ("f11", false) => Some(Step::Into),
        ("f11", true) => Some(Step::Out),
        _ => None,
    }
}

impl Render for DebuggerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.files_panel == Some(FilesPanel::Search) {
            self.refresh_code_search(cx);
        }
        self.sync_debug_list();
        let body = match self.status {
            Status::Connected => self.render_columns(window, cx),
            Status::Disconnected | Status::Connecting => self.render_connect(cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(PAGE_GAP))
            .track_focus(&self.page_focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|page, _: &MouseDownEvent, window, cx| {
                    if !page.page_focus.contains_focused(window, cx) {
                        window.focus(&page.page_focus, cx);
                    }
                }),
            )
            .capture_key_down(cx.listener(Self::handle_key))
            .child(self.render_toolbar(cx))
            .child(body)
            .children(self.render_value_hover(cx))
    }
}
