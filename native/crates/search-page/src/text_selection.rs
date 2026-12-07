use std::ops::Range;

use gpui::{MouseButton, Pixels, Point, TextLayout, point};

/// A line of a code view and a byte in its text as shown, tabs expanded.
pub type TextPoint = (usize, usize);

/// Text selected in a read-only code view by dragging, double clicking (a word) or triple clicking (a line).
pub struct TextSelection {
    anchor: TextPoint,
    head: TextPoint,
    is_dragging: bool,
}

impl TextSelection {
    /// `shown_line` is the clicked line as drawn, tabs expanded.
    pub fn start(at: TextPoint, click_count: usize, shown_line: &str) -> Self {
        let (line, byte) = at;
        let range = match click_count {
            0 | 1 => byte..byte,
            2 => word_at(shown_line, byte),
            _ => 0..shown_line.len(),
        };
        Self {
            anchor: (line, range.start),
            head: (line, range.end),
            is_dragging: click_count <= 1,
        }
    }

    /// Tells whether the selection changed. Any move without the left button ends the drag.
    pub fn drag_to(&mut self, to: TextPoint, pressed: Option<MouseButton>) -> bool {
        if !self.is_dragging {
            return false;
        }
        if pressed != Some(MouseButton::Left) {
            self.is_dragging = false;
            return false;
        }
        let is_moved = self.head != to;
        self.head = to;
        is_moved
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    fn ordered(&self) -> (TextPoint, TextPoint) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// The bytes selected on a line of `length` bytes.
    pub fn on_line(&self, line: usize, length: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if line < start.0 || line > end.0 {
            return None;
        }
        let first = if line == start.0 { start.1 } else { 0 };
        let last = if line == end.0 { end.1 } else { length };
        (first < last).then(|| first.min(length)..last.min(length))
    }

    /// `shown_line` gives each line as drawn, tabs expanded.
    pub fn text(&self, shown_line: impl Fn(usize) -> String) -> String {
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
pub fn byte_at(layout: &TextLayout, position: Point<Pixels>) -> usize {
    let middle = layout.bounds().center().y;
    layout
        .index_for_position(point(position.x, middle))
        .unwrap_or_else(|closest| closest)
}

#[derive(PartialEq)]
enum CharClass {
    Word,
    Space,
    Other(char),
}

fn class_of(character: char) -> CharClass {
    if character.is_alphanumeric() || character == '_' || character == '$' {
        CharClass::Word
    } else if character.is_whitespace() {
        CharClass::Space
    } else {
        CharClass::Other(character)
    }
}

/// The run of characters like the one at `byte`: a word, a run of spaces, or repeated punctuation such as `===`.
fn word_at(text: &str, byte: usize) -> Range<usize> {
    let byte = byte.min(text.len());
    let Some(character) = text[byte..]
        .chars()
        .next()
        .or_else(|| text[..byte].chars().next_back())
    else {
        return byte..byte;
    };
    let class = class_of(character);
    let start = text[..byte]
        .char_indices()
        .rev()
        .take_while(|(_, before)| class_of(*before) == class)
        .last()
        .map_or(byte, |(at, _)| at);
    let end = text[byte..]
        .char_indices()
        .find(|(_, after)| class_of(*after) != class)
        .map_or(text.len(), |(at, _)| byte + at);
    start..end.max(byte + character.len_utf8()).min(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(anchor: TextPoint, head: TextPoint) -> TextSelection {
        TextSelection {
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
    fn a_double_click_takes_the_word_or_the_run_it_lands_on() {
        let text = "if (isOpened === ação) {";
        let word = |byte| &text[word_at(text, byte)];

        assert_eq!(word(6), "isOpened");
        assert_eq!(word(4), "isOpened");
        assert_eq!(word(14), "===");
        assert_eq!(word(18), "ação");
        assert_eq!(word(2), " ");
        assert_eq!(word(text.len()), "{");
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn a_triple_click_takes_the_line_and_neither_drags() {
        let mut line = TextSelection::start((3, 5), 3, "let value = 1;");

        assert_eq!(line.on_line(3, 14), Some(0..14));
        assert!(!line.drag_to((4, 0), Some(MouseButton::Left)));
        assert_eq!(
            TextSelection::start((0, 3), 2, "a.b.c").on_line(0, 5),
            Some(3..4)
        );
    }

    #[test]
    fn copies_the_selected_part_of_each_line() {
        let lines = ["const a = 1", "", "let b = 2"];
        let copied = selection((0, 6), (2, 5)).text(|line| lines[line].to_owned());

        assert_eq!(copied, "a = 1\n\nlet b");
    }
}
