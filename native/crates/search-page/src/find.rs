use std::ops::Range;

use gpui::{
    AppContext as _, ClickEvent, Context, Div, Entity, ParentElement as _, ScrollStrategy,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
};
use gpui_kit_assets::IconName;
use toolbox_core::preview::Preview;
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, REM};

use crate::page::{LoadedPreview, SearchPage};

/// The web UI's `MAX_FIND_MATCHES`.
pub const MAX_FIND_MATCHES: usize = 10_000;

const TEXT_XS: f32 = 0.75 * REM;
const ICON_SIZE: f32 = REM;

/// `line` counts from 0, `range` is in bytes of that line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineMatch {
    pub line: usize,
    pub range: Range<usize>,
}

/// Every occurrence of `query` in reading order, ignoring case, as `find-in-lines.ts` finds them.
pub fn find_in_lines(lines: &[String], query: &str) -> Vec<LineMatch> {
    let wanted = query.to_lowercase();
    let mut matches = Vec::new();
    if wanted.is_empty() {
        return matches;
    }

    for (line, text) in lines.iter().enumerate() {
        let (lower, original_at) = lowercase_with_offsets(text);
        let mut from = 0;
        while let Some(found) = lower[from..].find(&wanted) {
            if matches.len() == MAX_FIND_MATCHES {
                return matches;
            }
            let start = from + found;
            from = start + wanted.len();
            matches.push(LineMatch {
                line,
                range: original_at[start]..original_at[from],
            });
        }
    }

    matches
}

/// The lowercase text, and for each of its bytes (plus the end) the byte of the original it came from: lowercasing
/// can change a character's length.
fn lowercase_with_offsets(text: &str) -> (String, Vec<usize>) {
    let mut lower = String::with_capacity(text.len());
    let mut original_at = Vec::with_capacity(text.len() + 1);
    for (byte, character) in text.char_indices() {
        let before = lower.len();
        lower.extend(character.to_lowercase());
        original_at.extend(std::iter::repeat_n(byte, lower.len() - before));
    }
    original_at.push(text.len());

    (lower, original_at)
}

/// The find bar of the preview: its field and what it found in the file shown.
pub struct FindState {
    pub input: Entity<InputState>,
    pub matches: Vec<LineMatch>,
    pub current: usize,
    _input_events: Subscription,
}

impl FindState {
    pub fn current_match(&self) -> Option<&LineMatch> {
        self.matches.get(self.current)
    }
}

impl SearchPage {
    /// Ctrl+F: opens the bar, or selects its query again when it is open.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text_lines().is_none() {
            return;
        }
        if self.find.is_none() {
            let input =
                cx.new(|cx| InputState::new(window, cx).placeholder(t("search.find.placeholder")));
            let input_events =
                cx.subscribe(&input, |page, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => page.refresh_find(cx),
                    InputEvent::PressEnter { shift, .. } => {
                        page.move_find(if *shift { -1 } else { 1 }, cx)
                    }
                    _ => {}
                });
            self.find = Some(FindState {
                input,
                matches: Vec::new(),
                current: 0,
                _input_events: input_events,
            });
        }
        if let Some(find) = &self.find {
            find.input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn close_find(&mut self, cx: &mut Context<Self>) {
        self.find = None;
        self.reveal_line();
        cx.notify();
    }

    pub(crate) fn is_finding(&self, cx: &gpui::App) -> bool {
        self.find
            .as_ref()
            .is_some_and(|find| !find.input.read(cx).value().is_empty())
    }

    /// Finds again in the file shown: after typing, and when another file's preview arrives.
    pub(crate) fn refresh_find(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        let query = find.input.read(cx).value().to_string();
        let matches = self
            .text_lines()
            .map_or_else(Vec::new, |lines| find_in_lines(lines, &query));
        if let Some(find) = &mut self.find {
            find.matches = matches;
            find.current = 0;
        }
        self.reveal_find();
        cx.notify();
    }

    fn move_find(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        find.current = (find.current as isize + step).rem_euclid(count as isize) as usize;
        self.reveal_find();
        cx.notify();
    }

    fn reveal_find(&self) {
        if let Some(found) = self.find.as_ref().and_then(FindState::current_match) {
            self.preview_scroll
                .scroll_to_item_strict(found.line, ScrollStrategy::Center);
        }
    }

    pub(crate) fn text_lines(&self) -> Option<&[String]> {
        match &self.loaded {
            Some(LoadedPreview {
                preview: Ok(Preview::Text { lines, .. }),
                ..
            }) => Some(lines),
            _ => None,
        }
    }

    pub(crate) fn render_find_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let find = self.find.as_ref()?;
        let palette = *cx.palette();
        let is_showing_results = !find.input.read(cx).value().is_empty();
        let total = find.matches.len();
        let count = is_showing_results.then(|| {
            if total == 0 {
                t("search.find.none")
            } else {
                t_with(
                    "search.find.count",
                    &[
                        ("current", (find.current + 1).into()),
                        ("total", total.into()),
                    ],
                )
            }
        });
        let button = |id: &'static str, icon: IconName, label_key: &str| {
            Button::new(id)
                .ghost()
                .xsmall()
                .icon(Icon::new(icon).size(px(ICON_SIZE)))
                .tooltip(t(label_key))
        };

        Some(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(0.5 * REM))
                .border_t_1()
                .border_color(palette.border)
                .bg(palette.card)
                .px(px(0.75 * REM))
                .py(px(0.375 * REM))
                .child(
                    Icon::new(IconName::Search)
                        .size(px(ICON_SIZE))
                        .text_color(palette.muted_foreground),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&find.input).appearance(false).small()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(MONO_FONT)
                        .text_size(px(TEXT_XS))
                        .text_color(palette.muted_foreground)
                        .children(count),
                )
                .child(
                    button("find-previous", IconName::ChevronUp, "search.find.previous")
                        .disabled(total == 0)
                        .on_click(
                            cx.listener(|page, _: &ClickEvent, _, cx| page.move_find(-1, cx)),
                        ),
                )
                .child(
                    button("find-next", IconName::ChevronDown, "search.find.next")
                        .disabled(total == 0)
                        .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.move_find(1, cx))),
                )
                .child(
                    button("find-close", IconName::X, "search.find.close")
                        .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.close_find(cx))),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn finds_every_occurrence_ignoring_case_in_reading_order() {
        let found = find_in_lines(
            &lines(&["const engine = useEngine();", "", "return ENGINE.state;"]),
            "engine",
        );

        let places: Vec<(usize, Range<usize>)> = found
            .into_iter()
            .map(|found| (found.line, found.range))
            .collect();
        assert_eq!(places, vec![(0, 6..12), (0, 18..24), (2, 7..13)]);
    }

    #[test]
    fn finds_nothing_for_an_empty_query_and_never_overlaps() {
        assert!(find_in_lines(&lines(&["abc"]), "").is_empty());
        assert_eq!(find_in_lines(&lines(&["aaaa"]), "aa").len(), 2);
    }

    #[test]
    fn keeps_byte_ranges_of_the_original_when_lowercase_changes_length() {
        let text = "İd = AÇÃO";
        let found = find_in_lines(&lines(&[text]), "ação");

        assert_eq!(&text[found[0].range.clone()], "AÇÃO");
    }
}
