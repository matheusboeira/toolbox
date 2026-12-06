use std::{collections::HashSet, ops::Range, sync::Arc, time::Duration};

use gpui::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, Task,
    UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};
use gpui_component::{
    Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use search_page::{
    ContentOptions, expand_tabs, match_style, option_toggles,
    scope::{FileScope, ScopeFields, scope_chip},
    search_run::{self, SearchMode, SearchRequest, SearchState, ShowsSearch},
};
use toolbox_core::search::SearchGeneration;
use toolbox_i18n::{Param, error_text, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM};

use crate::{
    disk_hits::disk_hits,
    page::DebuggerPage,
    project_folder::project_path,
    scripts::Source,
    source_search::{
        HitRow, SourceHit, SourceHits, SourceQuery, SourceSearch, hit_rows, scope_matcher,
        search_sources, text_pattern,
    },
    urls::path_of,
};

const QUERY_KEY: &str = "toolbox.debugger.search.query";
const OPTIONS_KEY: &str = "toolbox.debugger.search.options";
const SCOPE_KEY: &str = "toolbox.debugger.search.scope";
/// The wait after the last key before searching, the web UI's `SEARCH_DELAY_MILLISECONDS`.
const SEARCH_DELAY: Duration = Duration::from_millis(425);
const ROW_HEIGHT: f32 = 1.5 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const LINE_NUMBER_WIDTH: f32 = 2. * REM;
const ICON_SIZE: f32 = 0.875 * REM;

/// What the project folder search last ran for.
#[derive(Clone, PartialEq)]
struct DiskQuery {
    folder: String,
    text: String,
    options: ContentOptions,
}

/// The query, its options and scope, as the web UI stores them, and the search they settle into.
pub struct CodeSearch {
    pub input: Entity<InputState>,
    query: String,
    options: ContentOptions,
    scope: FileScope,
    scope_fields: ScopeFields,
    is_scope_shown: bool,
    result: Option<SourceSearch>,
    is_stale: bool,
    collapsed_urls: HashSet<String>,
    debounce: Option<Task<()>>,
    searching: Option<Task<()>>,
    scroll: UniformListScrollHandle,
    disk: SearchState,
    disk_query: Option<DiskQuery>,
    disk_generation: Arc<SearchGeneration>,
    _disk_task: Option<Task<()>>,
    _input_events: Subscription,
}

impl CodeSearch {
    pub(crate) fn hit_count(&self) -> Option<usize> {
        self.result.as_ref().map(|result| result.hit_count)
    }

    pub fn new(window: &mut Window, cx: &mut Context<DebuggerPage>) -> Self {
        let query: String = cx.store().get(QUERY_KEY).unwrap_or_default();
        let scope: FileScope = cx.store().get(SCOPE_KEY).unwrap_or_default();
        let options = cx.store().get(OPTIONS_KEY).unwrap_or_default();
        let stored = query.clone();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("debugger.codeSearch.placeholder"))
                .default_value(stored)
        });
        let input_events = cx.subscribe_in(&input, window, DebuggerPage::code_input_changed);
        Self {
            input,
            query,
            options,
            scope_fields: ScopeFields::new(&scope, window, cx, DebuggerPage::code_scope_changed),
            is_scope_shown: scope.is_scoped(),
            scope,
            result: None,
            is_stale: true,
            collapsed_urls: HashSet::new(),
            debounce: None,
            searching: None,
            scroll: UniformListScrollHandle::new(),
            disk: SearchState::default(),
            disk_query: None,
            disk_generation: Arc::default(),
            _disk_task: None,
            _input_events: input_events,
        }
    }

    /// The page's files changed: search them again at the next render with the search panel shown.
    pub fn mark_stale(&mut self) {
        self.is_stale = true;
    }
}

impl DebuggerPage {
    /// `None` while there is no query, so nothing counts zero results before a search has run. Both the page's
    /// files and the project folder's are searched in the background; files that load meanwhile wait for the search
    /// running to end, so a load of many scripts searches a few times, not once per script.
    pub(crate) fn refresh_code_search(&mut self, cx: &mut Context<Self>) {
        self.follow_disk_search(cx);
        let search = &mut self.code_search;
        if !search.is_stale || search.searching.is_some() {
            return;
        }
        search.is_stale = false;
        if search.query.trim().is_empty() {
            search.result = None;
            return;
        }
        let (text, options, scope) = (search.query.clone(), search.options, search.scope.clone());
        let sources: Vec<Source> = self.sources.values().cloned().collect();
        search.searching = Some(cx.spawn(async move |page, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let query = SourceQuery {
                        text: &text,
                        options,
                        scope: &scope,
                    };
                    search_sources(sources.iter(), &query)
                })
                .await;
            page.update(cx, |page, cx| page.searched_code(result, cx))
                .ok();
        }));
    }

    fn searched_code(&mut self, mut result: SourceSearch, cx: &mut Context<Self>) {
        self.add_disk_hits(&mut result);
        self.code_search.result = Some(result);
        self.code_search.searching = None;
        cx.notify();
    }

    fn add_disk_hits(&self, result: &mut SourceSearch) {
        let Some(project) = self.project() else {
            return;
        };
        let loaded_paths = self
            .sources
            .keys()
            .filter_map(|url| project_path(url))
            .collect();
        let is_in_scope = scope_matcher(&self.code_search.scope);
        let added = disk_hits(
            &self.code_search.disk.files,
            project,
            &loaded_paths,
            is_in_scope,
        );
        result.hit_count += added.iter().map(|file| file.hits.len()).sum::<usize>();
        result.files.extend(added);
    }

    /// A regular expression that does not compile searches no folder.
    fn follow_disk_search(&mut self, cx: &mut Context<Self>) {
        let search = &self.code_search;
        let wanted = self
            .project()
            .filter(|_| !search.query.trim().is_empty())
            .map(|project| DiskQuery {
                folder: project.folder.clone(),
                text: search.query.trim().to_owned(),
                options: search.options,
            });
        if wanted == self.code_search.disk_query {
            return;
        }
        let search = &mut self.code_search;
        search.disk_query = wanted.clone();
        search.disk = SearchState::default();
        search.is_stale = true;
        search.disk_generation.start();
        let generation = Arc::clone(&search.disk_generation);
        let runnable = wanted.filter(|wanted| text_pattern(&wanted.text, wanted.options).is_some());
        search._disk_task = runnable.map(|wanted| {
            let request = SearchRequest {
                text: wanted.text,
                mode: SearchMode::Content,
                roots: vec![wanted.folder],
                filter: String::new(),
                options: wanted.options,
            };
            search_run::start(request, &generation, cx)
        });
    }

    pub(crate) fn code_input_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.code_search.debounce = Some(cx.spawn(async move |page, cx| {
                    cx.background_executor().timer(SEARCH_DELAY).await;
                    page.update(cx, |page, cx| page.settle_code_query(cx)).ok();
                }));
            }
            InputEvent::PressEnter { .. } => {
                let typed = input.read(cx).value().to_string();
                if typed != self.code_search.query {
                    self.settle_code_query(cx);
                }
                self.open_first_hit(window, cx);
            }
            _ => {}
        }
    }

    fn settle_code_query(&mut self, cx: &mut Context<Self>) {
        let search = &mut self.code_search;
        search.debounce = None;
        search.query = search.input.read(cx).value().to_string();
        search.collapsed_urls.clear();
        search.is_stale = true;
        let _ = cx.store_mut().set(QUERY_KEY, &self.code_search.query);
        cx.notify();
    }

    fn open_first_hit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_code_search(cx);
        let first = self
            .code_search
            .result
            .as_ref()
            .and_then(|search| search.files.first())
            .and_then(|file| Some((file.url.clone(), file.hits.first()?.line)));
        if let Some((url, line)) = first {
            self.open_place(&url, Some(line), window, cx);
        }
    }

    pub(crate) fn code_scope_changed(&mut self, cx: &mut Context<Self>) {
        self.code_search.scope = self.code_search.scope_fields.scope(cx);
        self.code_search.is_stale = true;
        let _ = cx.store_mut().set(SCOPE_KEY, &self.code_search.scope);
        cx.notify();
    }

    fn clear_code_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code_search.scope_fields.clear(window, cx);
        self.code_scope_changed(cx);
    }

    fn change_code_options(&mut self, options: ContentOptions, cx: &mut Context<Self>) {
        self.code_search.options = options;
        self.code_search.is_stale = true;
        let _ = cx.store_mut().set(OPTIONS_KEY, &options);
        cx.notify();
    }

    fn toggle_code_scope_shown(&mut self, cx: &mut Context<Self>) {
        self.code_search.is_scope_shown = !self.code_search.is_scope_shown;
        cx.notify();
    }

    fn toggle_hit_file(&mut self, url: &str, cx: &mut Context<Self>) {
        let collapsed = &mut self.code_search.collapsed_urls;
        if !collapsed.remove(url) {
            collapsed.insert(url.to_owned());
        }
        cx.notify();
    }

    /// The search bar, its scope, then the hint before any query or the results after one.
    pub(crate) fn render_code_search(&self, content: Div, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let search = &self.code_search;
        let scope = if search.is_scope_shown {
            Some(
                search
                    .scope_fields
                    .render(&palette)
                    .flex_col()
                    .gap(px(0.5 * REM)),
            )
        } else {
            search.scope.is_scoped().then(|| {
                scope_chip(
                    &search.scope,
                    &palette,
                    cx.listener(|page, _: &ClickEvent, _, cx| page.toggle_code_scope_shown(cx)),
                    cx.listener(|page, _: &ClickEvent, window, cx| {
                        page.clear_code_scope(window, cx)
                    }),
                )
            })
        };
        let results = match &search.result {
            None => muted_note(&palette)
                .child(t("debugger.codeSearch.hint"))
                .into_any_element(),
            Some(result) => self.render_hits(result, &palette, cx),
        };
        content
            .child(self.render_code_search_bar(&palette, cx))
            .children(scope)
            .child(results)
    }

    fn render_code_search_bar(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let search = &self.code_search;
        let page = cx.entity().downgrade();
        let toggles = option_toggles(search.options, true, palette, move |options, cx| {
            page.update(cx, |page, cx| page.change_code_options(options, cx))
                .ok();
        });
        let scope_icon = Icon::new(IconName::Funnel)
            .size(px(ICON_SIZE))
            .when(search.scope.is_scoped(), |icon| {
                icon.text_color(palette.primary_ink)
            });
        div()
            .flex()
            .items_center()
            .gap(px(0.25 * REM))
            .child(
                div().flex_1().min_w_0().font_family(MONO_FONT).child(
                    Input::new(&search.input)
                        .small()
                        .aria_label(t("debugger.codeSearch.label"))
                        .prefix(
                            Icon::new(IconName::Search)
                                .size(px(ICON_SIZE))
                                .text_color(palette.muted_foreground),
                        )
                        .suffix(toggles),
                ),
            )
            .child(
                Button::new("code-search-scope")
                    .ghost()
                    .small()
                    .icon(scope_icon)
                    .tooltip(t("debugger.codeSearch.scope"))
                    .selected(search.is_scope_shown)
                    .on_click(
                        cx.listener(|page, _: &ClickEvent, _, cx| page.toggle_code_scope_shown(cx)),
                    ),
            )
    }

    fn render_hits(
        &self,
        result: &SourceSearch,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let summary = if result.is_invalid_pattern {
            div()
                .px(px(0.25 * REM))
                .text_color(palette.destructive)
                .child(t("errors.invalid-pattern"))
        } else {
            let count = t_with(
                "debugger.codeSearch.summary",
                &[
                    ("count", Param::Number(result.hit_count as i64)),
                    ("files", Param::Number(result.files.len() as i64)),
                ],
            );
            let truncated = result
                .is_truncated
                .then(|| format!(" {}", t("debugger.codeSearch.truncated")));
            muted_note(palette).child(count + &truncated.unwrap_or_default())
        };
        let disk_failure = self.code_search.disk.error.as_ref().map(|code| {
            div()
                .px(px(0.25 * REM))
                .text_color(palette.destructive)
                .child(format!(
                    "{}. {}",
                    t("debugger.codeSearch.diskFailed"),
                    error_text(code)
                ))
        });
        let rows = hit_rows(&result.files, &self.code_search.collapsed_urls);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .child(summary)
            .children(disk_failure)
            .child(
                uniform_list(
                    "code-search-rows",
                    rows.len(),
                    cx.processor(|page, range: Range<usize>, _window, cx| {
                        page.render_hit_rows(range, cx)
                    }),
                )
                .track_scroll(&self.code_search.scroll)
                .flex_1()
                .min_h_0(),
            )
            .into_any_element()
    }

    fn render_hit_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = *cx.palette();
        let Some(result) = &self.code_search.result else {
            return Vec::new();
        };
        let rows = hit_rows(&result.files, &self.code_search.collapsed_urls);
        range
            .filter_map(|index| {
                let row = rows.get(index)?;
                Some(match *row {
                    HitRow::File { file, is_open } => {
                        self.render_hit_file(index, (&result.files[file], is_open), &palette, cx)
                    }
                    HitRow::Hit { file, hit } => {
                        let hits = &result.files[file];
                        self.render_hit_line(index, (&hits.url, &hits.hits[hit]), &palette, cx)
                    }
                })
            })
            .collect()
    }

    fn render_hit_file(
        &self,
        index: usize,
        (hits, is_open): (&SourceHits, bool),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = path_of(&hits.url).trim_start_matches('/').to_owned();
        let cut = path.rfind('/').map_or(0, |cut| cut + 1);
        let (folder, name) = path.split_at(cut);
        let title: SharedString = path.clone().into();
        let first_line = hits.hits.first().map_or(0, |hit| hit.line);
        let (toggled, picked) = (hits.url.clone(), hits.url.clone());
        let toggle_label: SharedString = t(if is_open {
            "debugger.codeSearch.collapse"
        } else {
            "debugger.codeSearch.expand"
        })
        .into();
        let chevron = if is_open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        div()
            .flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .h(px(ROW_HEIGHT))
            .when(index > 0, |row| {
                row.border_t_1().border_color(palette.border)
            })
            .child(
                div()
                    .id(("hit-file-toggle", index))
                    .flex_shrink_0()
                    .p(px(0.125 * REM))
                    .rounded(px(ROW_RADIUS))
                    .text_color(palette.muted_foreground)
                    .hover(|toggle| toggle.bg(palette.accent))
                    .tooltip(move |window, cx| Tooltip::new(toggle_label.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.toggle_hit_file(&toggled, cx)
                    }))
                    .child(Icon::new(chevron).size(px(ICON_SIZE))),
            )
            .child(
                div()
                    .id(("hit-file", index))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap(px(0.375 * REM))
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.open_place(&picked, Some(first_line), window, cx)
                    }))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(palette.muted_foreground)
                            .child(folder.to_owned()),
                    ),
            )
            .when(hits.is_on_disk, |row| {
                row.child(
                    div()
                        .id(("hit-file-on-disk", index))
                        .flex_shrink_0()
                        .text_color(palette.muted_foreground)
                        .tooltip(|window, cx| {
                            Tooltip::new(t("debugger.codeSearch.onDisk")).build(window, cx)
                        })
                        .child(Icon::new(IconName::HardDrive).size(px(ICON_SIZE))),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(0.375 * REM))
                    .rounded_full()
                    .bg(palette.muted)
                    .text_color(palette.muted_foreground)
                    .child(hits.hits.len().to_string()),
            )
            .into_any_element()
    }

    fn render_hit_line(
        &self,
        index: usize,
        (url, hit): (&str, &SourceHit),
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let url = url.to_owned();
        let line = hit.line;
        let ranges: Vec<Range<usize>> = hit.ranges.iter().map(|&(start, end)| start..end).collect();
        let (text, ranges) = expand_tabs(&hit.text, &ranges);
        let highlights: Vec<_> = ranges
            .into_iter()
            .map(|range| (range, match_style(palette.match_hit)))
            .collect();
        let title: SharedString = text.clone().into();
        div()
            .id(("hit-line", index))
            .flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(0.5 * REM))
            .h(px(ROW_HEIGHT))
            .pr(px(0.25 * REM))
            .rounded(px(ROW_RADIUS))
            .font_family(MONO_FONT)
            .hover(|row| row.bg(palette.accent))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.open_place(&url, Some(line), window, cx)
            }))
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(LINE_NUMBER_WIDTH))
                    .text_right()
                    .text_color(palette.muted_foreground)
                    .child((line + 1).to_string()),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(StyledText::new(text).with_highlights(highlights)),
            )
            .into_any_element()
    }
}

fn muted_note(palette: &Palette) -> Div {
    div()
        .px(px(0.25 * REM))
        .text_color(palette.muted_foreground)
}

impl ShowsSearch for DebuggerPage {
    fn search_state(&mut self) -> &mut SearchState {
        &mut self.code_search.disk
    }

    fn search_finished(&mut self, _: &mut Context<Self>) {
        self.code_search.mark_stale();
    }
}
