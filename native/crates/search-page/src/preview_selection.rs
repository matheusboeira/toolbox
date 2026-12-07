use std::ops::Range;

use gpui::{ClipboardItem, Context, MouseButton, Window};

use crate::{
    page::SearchPage,
    rows::expand_tabs,
    text_selection::{TextPoint, TextSelection},
};

impl SearchPage {
    fn shown_preview_line(&self, line: usize) -> String {
        self.text_lines()
            .and_then(|lines| lines.get(line))
            .map(|text| expand_tabs(text, &[]).0)
            .unwrap_or_default()
    }

    pub(crate) fn start_preview_selection(
        &mut self,
        at: TextPoint,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.shown_preview_line(at.0);
        self.preview_selection = Some(TextSelection::start(at, click_count, &shown));
        window.focus(&self.page_focus, cx);
        cx.notify();
    }

    pub(crate) fn extend_preview_selection(
        &mut self,
        to: TextPoint,
        pressed: Option<MouseButton>,
        cx: &mut Context<Self>,
    ) {
        let is_moved = self
            .preview_selection
            .as_mut()
            .is_some_and(|selection| selection.drag_to(to, pressed));
        if is_moved {
            cx.notify();
        }
    }

    pub(crate) fn preview_selected_on(&self, line: usize, length: usize) -> Option<Range<usize>> {
        self.preview_selection.as_ref()?.on_line(line, length)
    }

    /// Tells whether there was text to copy.
    pub(crate) fn copy_preview_selection(&self, cx: &mut Context<Self>) -> bool {
        let Some(selection) = self
            .preview_selection
            .as_ref()
            .filter(|selection| !selection.is_empty())
        else {
            return false;
        };
        let text = selection.text(|line| self.shown_preview_line(line));
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }
}
