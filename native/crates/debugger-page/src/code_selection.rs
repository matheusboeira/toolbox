use std::ops::Range;

use gpui::{ClipboardItem, Context, MouseButton, Pixels, Point, TextLayout, Window, point};
use search_page::expand_tabs;

use crate::page::DebuggerPage;

/// A line of the code view and a byte in its text as shown, tabs expanded.
pub(crate) type TextPoint = (usize, usize);

/// Text dragged over in the code view, which Ctrl+C copies.
pub(crate) struct CodeSelection {
    url: String,
    anchor: TextPoint,
    head: TextPoint,
    is_dragging: bool,
}

impl CodeSelection {
    fn ordered(&self) -> (TextPoint, TextPoint) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// The bytes selected on a line of `length` bytes.
    fn on_line(&self, line: usize, length: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if line < start.0 || line > end.0 {
            return None;
        }
        let first = if line == start.0 { start.1 } else { 0 };
        let last = if line == end.0 { end.1 } else { length };
        (first < last).then(|| first.min(length)..last.min(length))
    }

    fn text(&self, shown_line: impl Fn(usize) -> String) -> String {
        let (start, end) = self.ordered();
        (start.0..=end.0)
            .map(|line| {
                let text = shown_line(line);
                let range = self.on_line(line, text.len()).unwrap_or_default();
                text[range].to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The byte nearest the pointer on a line, wherever it is vertically, so a drag past the text still lands on it.
pub(crate) fn byte_at(layout: &TextLayout, position: Point<Pixels>) -> usize {
    let middle = layout.bounds().center().y;
    layout
        .index_for_position(point(position.x, middle))
        .unwrap_or_else(|closest| closest)
}

impl DebuggerPage {
    pub(crate) fn start_selection(
        &mut self,
        at: TextPoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = self.shown_source().map(|source| source.url.clone()) else {
            return;
        };
        window.focus(&self.page_focus, cx);
        self.code_selection = Some(CodeSelection {
            url,
            anchor: at,
            head: at,
            is_dragging: true,
        });
        cx.notify();
    }

    // shortcut: a drag past the top or bottom does not scroll the view, add autoscroll if long selections are common.
    pub(crate) fn extend_selection(
        &mut self,
        to: TextPoint,
        pressed: Option<MouseButton>,
        cx: &mut Context<Self>,
    ) {
        let Some(selection) = self
            .code_selection
            .as_mut()
            .filter(|selection| selection.is_dragging)
        else {
            return;
        };
        if pressed != Some(MouseButton::Left) {
            selection.is_dragging = false;
            return;
        }
        if selection.head != to {
            selection.head = to;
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
            .filter(|selection| selection.url == url)?
            .on_line(line, length)
    }

    /// Tells whether there was text to copy.
    // shortcut: tabs are copied as the spaces the view shows, map back to the source bytes if tabs must survive.
    pub(crate) fn copy_selection(&self, cx: &mut Context<Self>) -> bool {
        let Some(source) = self.shown_source() else {
            return false;
        };
        let Some(selection) = self
            .code_selection
            .as_ref()
            .filter(|selection| selection.url == source.url && selection.anchor != selection.head)
        else {
            return false;
        };
        let text = selection.text(|line| {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(anchor: TextPoint, head: TextPoint) -> CodeSelection {
        CodeSelection {
            url: String::new(),
            anchor,
            head,
            is_dragging: false,
        }
    }

    #[test]
    fn selects_from_the_first_byte_to_the_last_across_lines() {
        let backwards = selection((2, 3), (0, 4));

        assert_eq!(backwards.on_line(0, 10), Some(4..10));
        assert_eq!(backwards.on_line(1, 6), Some(0..6));
        assert_eq!(backwards.on_line(2, 10), Some(0..3));
        assert_eq!(backwards.on_line(3, 10), None);
    }

    #[test]
    fn copies_the_selected_part_of_each_line() {
        let lines = ["const a = 1", "", "let b = 2"];
        let copied = selection((0, 6), (2, 5)).text(|line| lines[line].to_owned());

        assert_eq!(copied, "a = 1\n\nlet b");
    }
}
