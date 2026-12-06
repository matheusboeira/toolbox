use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, uniform_list,
};
use gpui_component::{Icon, Sizable as _, input::Input, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::{
    column_widths::ColumnSide,
    file_rows::{
        COLLAPSED_FOLDERS_KEY, FileRow, FileRowOptions, file_rows, folder_of, is_listed_file,
    },
    line_edits::edited_files,
    page::DebuggerPage,
    urls::{is_internal_source, is_library_source},
};

pub const FILES_PANEL_KEY: &str = "toolbox.sidePanel";
const CLOSED_PANEL: &str = "closed";

/// What the files column shows, stored by the same key and values as the web UI's side panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesPanel {
    Files,
    Search,
    Edited,
}

impl FilesPanel {
    pub const ALL: [Self; 3] = [Self::Files, Self::Search, Self::Edited];

    pub fn key(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Search => "search",
            Self::Edited => "edited",
        }
    }

    /// `None` while the user closed the column, the first panel when nothing was stored.
    pub fn stored(key: Option<&str>) -> Option<Self> {
        let Some(key) = key else {
            return Some(Self::Files);
        };
        Self::ALL.into_iter().find(|panel| panel.key() == key)
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Files => IconName::Files,
            Self::Search => IconName::Search,
            Self::Edited => IconName::FilePen,
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Files => "debugger.files.label",
            Self::Search => "debugger.codeSearch.tab",
            Self::Edited => "debugger.edited.tab",
        }
    }
}

pub(crate) const PANEL_RADIUS: f32 = 0.75 * REM;
pub(crate) const PANEL_HEADER_HEIGHT: f32 = 2.5 * REM;
pub(crate) const TEXT_XS: f32 = 0.75 * REM;
const TEXT_SM: f32 = 0.875 * REM;
const ROW_HEIGHT: f32 = 1.5 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const CHEVRON_SIZE: f32 = 0.875 * REM;

/// A card of the connected layout: a header as tall as the others', so the columns line up.
pub(crate) fn panel_card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(PANEL_RADIUS))
        .border_1()
        .border_color(palette.border)
        .bg(palette.card)
}

impl DebuggerPage {
    fn shown_rows(&self, cx: &Context<Self>) -> Vec<FileRow> {
        let filter = self.file_filter.read(cx).value().to_string();
        let options = FileRowOptions {
            filter: &filter,
            is_internal_shown: self.is_internal_shown,
            collapsed_folders: &self.collapsed_folders,
        };
        file_rows(self.sources.keys(), &options)
    }

    /// The files panels list the page's files, so they wait for a browser to connect.
    pub fn are_files_panels_ready(&self) -> bool {
        self.status == crate::page::Status::Connected
    }

    pub fn files_panel(&self) -> Option<FilesPanel> {
        self.files_panel
    }

    /// The badge on the panel's icon in the activity bar, as the web UI counts it.
    pub fn files_panel_count(&self, panel: FilesPanel) -> Option<usize> {
        match panel {
            FilesPanel::Files => None,
            FilesPanel::Search => self.code_search.hit_count(),
            FilesPanel::Edited => {
                Some(edited_files(&self.line_edits.edits).len()).filter(|count| *count > 0)
            }
        }
    }

    /// Picking the panel that is open closes the column, as in VS Code.
    pub fn toggle_files_panel(&mut self, panel: FilesPanel, cx: &mut Context<Self>) {
        let next = (self.files_panel != Some(panel)).then_some(panel);
        self.set_files_panel(next, cx);
    }

    /// Ctrl+B closes the column and opens the last panel again.
    pub(crate) fn toggle_last_files_panel(&mut self, cx: &mut Context<Self>) {
        let next = self.files_panel.is_none().then_some(self.last_files_panel);
        self.set_files_panel(next, cx);
    }

    pub(crate) fn show_files_panel(&mut self, panel: FilesPanel, cx: &mut Context<Self>) {
        self.set_files_panel(Some(panel), cx);
    }

    pub(crate) fn listed_current_url(&self) -> Option<String> {
        let url = &self.open_files.current.as_ref()?.url;
        is_listed_file(&self.sources, url).then(|| url.clone())
    }

    pub(crate) fn reveal_in_files(&mut self, cx: &mut Context<Self>) {
        self.show_files_panel(FilesPanel::Files, cx);
        self.follow_in_files(cx);
    }

    /// Scrolls the files list to the file in view, opening its folder, or the dev server's files if it is one.
    pub(crate) fn follow_in_files(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self.listed_current_url() else {
            return;
        };
        let folder = folder_of(&url);
        if self.collapsed_folders.contains(&folder) {
            self.toggle_folder(&folder, cx);
        }
        if is_internal_source(&url) {
            self.is_internal_shown = true;
        }
        let index = self
            .shown_rows(cx)
            .iter()
            .position(|row| matches!(row, FileRow::File { url: row_url, .. } if *row_url == url));
        if let Some(index) = index {
            self.files_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn set_files_panel(&mut self, panel: Option<FilesPanel>, cx: &mut Context<Self>) {
        self.files_panel = panel;
        self.last_files_panel = panel.unwrap_or(self.last_files_panel);
        let _ = cx.store_mut().set(
            FILES_PANEL_KEY,
            &panel.map_or(CLOSED_PANEL, FilesPanel::key),
        );
        cx.notify();
    }

    /// Ctrl+F selects the name filter, Ctrl+Shift+F the code search, each in its panel.
    pub(crate) fn focus_files_panel(
        &mut self,
        panel: FilesPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_files_panel(panel, cx);
        let input = match panel {
            FilesPanel::Files => &self.file_filter,
            FilesPanel::Search => &self.code_search.input,
            FilesPanel::Edited => return,
        };
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// shortcut: a fixed width, where the web UI's column has a drag handle; add one when the width gets in the way.
    pub(crate) fn render_files(
        &self,
        panel: FilesPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = *cx.palette();
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(0.5 * REM))
            .p(px(0.5 * REM))
            .text_size(px(TEXT_XS));
        let content = match panel {
            FilesPanel::Files => self.render_file_filter(content, window, cx),
            FilesPanel::Search => self.render_code_search(content, cx),
            FilesPanel::Edited => self.render_edited_files(content, cx),
        };

        panel_card(&palette)
            .w(px(self.files_width))
            .min_w(px(ColumnSide::Start.limits().min))
            .flex_shrink(1.)
            .child(self.render_files_header(panel, &palette))
            .child(content)
    }

    fn render_files_header(&self, panel: FilesPanel, palette: &Palette) -> Div {
        let count = self
            .sources
            .keys()
            .filter(|url| !is_library_source(url))
            .count();
        let count_title = t_with(
            "debugger.files.tabTitle",
            &[("count", Param::Number(count as i64))],
        );
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(px(PANEL_HEADER_HEIGHT))
            .px(px(0.75 * REM))
            .border_b_1()
            .border_color(palette.border)
            .text_size(px(TEXT_SM))
            .font_weight(FontWeight::MEDIUM)
            .child(t(panel.label_key()))
            .when(panel == FilesPanel::Files, |header| {
                header.child(
                    div()
                        .id("files-count")
                        .ml_auto()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(palette.muted_foreground)
                        .tooltip(move |window, cx| {
                            Tooltip::new(count_title.clone()).build(window, cx)
                        })
                        .child(count.to_string()),
                )
            })
    }

    fn render_file_filter(&self, content: Div, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let rows = self.shown_rows(cx);
        let list = if rows.is_empty() {
            div()
                .p(px(0.5 * REM))
                .text_color(cx.palette().muted_foreground)
                .child(t("debugger.sources.empty"))
                .into_any_element()
        } else {
            self.render_file_list(Rc::new(rows), window, cx)
        };
        content
            .child(Input::new(&self.file_filter).small().cleanable(true))
            .child(list)
    }

    /// The rows are worked out once per frame: the list asks for its visible range more than once.
    fn render_file_list(
        &self,
        rows: Rc<Vec<FileRow>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        uniform_list(
            "file-rows",
            rows.len(),
            cx.processor(move |page, range: Range<usize>, _window, cx| {
                let palette = *cx.palette();
                range
                    .filter_map(|index| {
                        let row = rows.get(index)?;
                        Some(page.render_file_row(index, row, &palette, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.files_scroll)
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_file_row(
        &self,
        index: usize,
        row: &FileRow,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base = div()
            .id(("file-row", index))
            .flex()
            .w_full()
            .items_center()
            .gap(px(0.25 * REM))
            .h(px(ROW_HEIGHT))
            .px(px(0.25 * REM))
            .rounded(px(ROW_RADIUS))
            .hover(|row| row.bg(palette.accent));
        match row {
            FileRow::Folder {
                path,
                count,
                is_open,
            } => {
                let folder = path.clone();
                base.text_color(palette.muted_foreground)
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.toggle_folder(&folder, cx)
                    }))
                    .child(chevron(*is_open))
                    .child(div().truncate().child(if path.is_empty() {
                        "/".to_owned()
                    } else {
                        path.clone()
                    }))
                    .child(div().ml_auto().pl(px(0.5 * REM)).child(count.to_string()))
                    .into_any_element()
            }
            FileRow::Internal { count } => base
                .text_color(palette.muted_foreground)
                .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                    page.is_internal_shown = !page.is_internal_shown;
                    cx.notify();
                }))
                .child(chevron(self.is_internal_shown))
                .child(t_with(
                    "debugger.files.internal",
                    &[("count", Param::Number(*count as i64))],
                ))
                .into_any_element(),
            FileRow::File { url, name, path } => {
                let picked = url.clone();
                let title: SharedString = path.clone().into();
                let is_shown = self
                    .open_files
                    .current
                    .as_ref()
                    .is_some_and(|place| &place.url == url);
                base.pl(px(REM))
                    .font_weight(FontWeight::MEDIUM)
                    .when(is_shown, |row| row.bg(palette.selected))
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, event: &ClickEvent, _, cx| {
                        page.open_source(&picked, None, cx);
                        if event.modifiers().control {
                            page.show(page.open_files.pin(&picked), cx);
                        }
                    }))
                    .child(div().truncate().child(name.clone()))
                    .into_any_element()
            }
        }
    }

    fn toggle_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        if !self.collapsed_folders.remove(folder) {
            self.collapsed_folders.insert(folder.to_owned());
        }
        let collapsed: Vec<&String> = self.collapsed_folders.iter().collect();
        let _ = cx.store_mut().set(COLLAPSED_FOLDERS_KEY, &collapsed);
        cx.notify();
    }
}

pub(crate) fn chevron(is_open: bool) -> Icon {
    let icon = if is_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    Icon::new(icon).size(px(CHEVRON_SIZE)).flex_shrink_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_panel_the_web_ui_stored() {
        assert_eq!(FilesPanel::stored(None), Some(FilesPanel::Files));
        assert_eq!(FilesPanel::stored(Some("edited")), Some(FilesPanel::Edited));
        assert_eq!(FilesPanel::stored(Some(CLOSED_PANEL)), None);
    }
}
