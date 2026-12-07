use gpui::{Context, Div, ScrollStrategy, Window};
use search_page::FindState;

use crate::page::DebuggerPage;

impl DebuggerPage {
    /// Ctrl+F on the code: opens the find bar under it, or selects its query again when it is open.
    pub(crate) fn open_code_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.code_find.is_none() {
            self.code_find = Some(FindState::new(
                window,
                cx,
                Self::refresh_code_find,
                Self::move_code_find,
            ));
        }
        if let Some(find) = &self.code_find {
            find.focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_code_find(&mut self, cx: &mut Context<Self>) {
        self.code_find = None;
        cx.notify();
    }

    /// Finds again in the file shown: after typing, and when another file is shown.
    pub(crate) fn refresh_code_find(&mut self, cx: &mut Context<Self>) {
        let Some(mut find) = self.code_find.take() else {
            return;
        };
        let lines = self.shown_source().map_or(&[][..], |source| &source.lines);
        find.find_in(lines, cx);
        self.code_find = Some(find);
        self.reveal_code_find();
        cx.notify();
    }

    fn move_code_find(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(find) = &mut self.code_find else {
            return;
        };
        find.step(step);
        self.reveal_code_find();
        cx.notify();
    }

    fn reveal_code_find(&self) {
        if let Some(found) = self.code_find.as_ref().and_then(FindState::current_match) {
            self.code_scroll
                .scroll_to_item_strict(found.line, ScrollStrategy::Center);
        }
    }

    pub(crate) fn render_code_find_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let find = self.code_find.as_ref()?;
        Some(find.render_bar(cx, Self::move_code_find, Self::close_code_find))
    }
}
