use std::ops::Range;

use gpui::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, Focusable as _, Hsla,
    ParentElement as _, ScrollStrategy, Styled as _, Subscription, Window, div, px,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
};
use gpui_kit_assets::IconName;
use toolbox_core::preview::Preview;
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TEXT_XS};

use crate::page::{LoadedPreview, SearchPage};

/// The web UI's `MAX_FIND_MATCHES`.
pub const MAX_FIND_MATCHES: usize = 10_000;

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

/// A find bar's field and what it found in the lines shown.
pub struct FindState {
    pub input: Entity<InputState>,
    pub matches: Vec<LineMatch>,
    pub current: usize,
    _input_events: Subscription,
}

/// What a find bar's host does when its query changes, or when the bar closes.
pub type FindRefresh<V> = fn(&mut V, &mut Context<V>);
/// Moves the current match by a step, back when negative.
pub type FindStep<V> = fn(&mut V, isize, &mut Context<V>);

impl FindState {
    pub fn new<V: 'static>(
        window: &mut Window,
        cx: &mut Context<V>,
        refresh: FindRefresh<V>,
        step: FindStep<V>,
    ) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(t("search.find.placeholder")));
        let input_events =
            cx.subscribe(&input, move |host, _, event: &InputEvent, cx| match event {
                InputEvent::Change => refresh(host, cx),
                InputEvent::PressEnter { shift, .. } => step(host, if *shift { -1 } else { 1 }, cx),
                _ => {}
            });
        Self {
            input,
            matches: Vec::new(),
            current: 0,
            _input_events: input_events,
        }
    }

    /// Ctrl+F on an open bar selects its query again.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }

    pub fn has_query(&self, cx: &App) -> bool {
        !self.input.read(cx).value().is_empty()
    }

    pub fn find_in(&mut self, lines: &[String], cx: &App) {
        let query = self.input.read(cx).value().to_string();
        self.matches = find_in_lines(lines, &query);
        self.current = 0;
    }

    /// Moves the current match, wrapping around.
    pub fn step(&mut self, step: isize) {
        let count = self.matches.len();
        if count > 0 {
            self.current = (self.current as isize + step).rem_euclid(count as isize) as usize;
        }
    }

    pub fn current_match(&self) -> Option<&LineMatch> {
        self.matches.get(self.current)
    }

    /// The matches on the line counted from 0, each with its background.
    pub fn on_line(&self, index: usize, palette: &Palette) -> Vec<(Range<usize>, Hsla)> {
        let current = self.current_match();
        let first = self.matches.partition_point(|found| found.line < index);
        self.matches[first..]
            .iter()
            .take_while(|found| found.line == index)
            .map(|found| {
                let background = if Some(found) == current {
                    palette.match_current
                } else {
                    palette.match_hit
                };
                (found.range.clone(), background)
            })
            .collect()
    }

    pub fn render_bar<V: 'static>(
        &self,
        cx: &mut Context<V>,
        step: FindStep<V>,
        close: FindRefresh<V>,
    ) -> Div {
        let palette = *cx.palette();
        let total = self.matches.len();
        let count = self.has_query(cx).then(|| {
            if total == 0 {
                t("search.find.none")
            } else {
                t_with(
                    "search.find.count",
                    &[
                        ("current", (self.current + 1).into()),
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
                    .child(Input::new(&self.input).appearance(false).small()),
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
                    .on_click(cx.listener(move |host, _: &ClickEvent, _, cx| step(host, -1, cx))),
            )
            .child(
                button("find-next", IconName::ChevronDown, "search.find.next")
                    .disabled(total == 0)
                    .on_click(cx.listener(move |host, _: &ClickEvent, _, cx| step(host, 1, cx))),
            )
            .child(
                button("find-close", IconName::X, "search.find.close")
                    .on_click(cx.listener(move |host, _: &ClickEvent, _, cx| close(host, cx))),
            )
    }
}

impl SearchPage {
    /// Ctrl+F: opens the bar, or selects its query again when it is open.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text_lines().is_none() {
            return;
        }
        if self.find.is_none() {
            self.find = Some(FindState::new(
                window,
                cx,
                Self::refresh_find,
                Self::move_find,
            ));
        }
        if let Some(find) = &self.find {
            find.focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_find(&mut self, cx: &mut Context<Self>) {
        self.find = None;
        self.reveal_line();
        cx.notify();
    }

    pub(crate) fn is_finding(&self, cx: &App) -> bool {
        self.find.as_ref().is_some_and(|find| find.has_query(cx))
    }

    /// Finds again in the file shown: after typing, and when another file's preview arrives.
    pub(crate) fn refresh_find(&mut self, cx: &mut Context<Self>) {
        let Some(mut find) = self.find.take() else {
            return;
        };
        find.find_in(self.text_lines().unwrap_or_default(), cx);
        self.find = Some(find);
        self.reveal_find();
        cx.notify();
    }

    fn move_find(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        find.step(step);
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
        Some(find.render_bar(cx, Self::move_find, Self::close_find))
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
