use std::ops::Range;

use gpui::{ClipboardItem, Context, MouseButton, Window};
use search_page::{
    expand_tabs,
    text_selection::{TextPoint, TextSelection},
};

use crate::page::DebuggerPage;

/// Text selected in the code view, which Ctrl+C copies.
pub(crate) struct CodeSelection {
    url: String,
    selection: TextSelection,
}

impl DebuggerPage {
    pub(crate) fn start_selection(
        &mut self,
        at: TextPoint,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.shown_source() else {
            return;
        };
        let shown = source
            .lines
            .get(at.0)
            .map(|text| expand_tabs(text, &[]).0)
            .unwrap_or_default();
        self.code_selection = Some(CodeSelection {
            url: source.url.clone(),
            selection: TextSelection::start(at, click_count, &shown),
        });
        window.focus(&self.page_focus, cx);
        cx.notify();
    }

    // shortcut: a drag past the top or bottom does not scroll the view, add autoscroll if long selections are common.
    pub(crate) fn extend_selection(
        &mut self,
        to: TextPoint,
        pressed: Option<MouseButton>,
        cx: &mut Context<Self>,
    ) {
        let is_moved = self
            .code_selection
            .as_mut()
            .is_some_and(|code| code.selection.drag_to(to, pressed));
        if is_moved {
            cx.notify();
        }
    }

    pub(crate) fn selection_on(
        &self,
        url: &str,
        line: usize,
        length: usize,
    ) -> Option<Range<usize>> {
        self.code_selection
            .as_ref()
            .filter(|code| code.url == url)?
            .selection
            .on_line(line, length)
    }

    /// Tells whether there was text to copy.
    // shortcut: tabs are copied as the spaces the view shows, map back to the source bytes if tabs must survive.
    pub(crate) fn copy_selection(&self, cx: &mut Context<Self>) -> bool {
        let Some(source) = self.shown_source() else {
            return false;
        };
        let Some(code) = self
            .code_selection
            .as_ref()
            .filter(|code| code.url == source.url && !code.selection.is_empty())
        else {
            return false;
        };
        let text = code.selection.text(|line| {
            source
                .lines
                .get(line)
                .map(|text| expand_tabs(&text.replace('\n', " "), &[]).0)
                .unwrap_or_default()
        });
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }
}
