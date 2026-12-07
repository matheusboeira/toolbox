use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, HighlightStyle, Hsla, InteractiveElement as _,
    IntoElement, ListHorizontalSizingBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText,
    combine_highlights, div, prelude::FluentBuilder as _, px, uniform_list,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _, DropdownButton},
    menu::PopupMenuItem,
    scroll::{ScrollableElement as _, ScrollbarAxis},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_core::{
    editors::{PREFERRED_EDITOR_KEY, preferring},
    open::OpenerInfo,
    preview::Preview,
    search::FoundFile,
};
use toolbox_i18n::{error_text, format_bytes, format_date, t};
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TEXT_SM, TEXT_XS, TINT_EMPHASIS};

use crate::{
    favorites::UNKNOWN_SIZE,
    kind::{extension_of, file_kind_of},
    open_menu::{OpenChoices, OpenHandler, open_with_menu},
    page::{LoadedPreview, SearchPage},
    results::{CARD_HEADER_HEIGHT, CARD_RADIUS, match_style},
    rows::{byte_ranges, expand_tabs, folder_of},
    text_selection::byte_at,
};

const TEXT_LG: f32 = 1.125 * REM;
/// `text-xs leading-relaxed`.
const LINE_HEIGHT: f32 = TEXT_XS * 1.625;
const LINE_NUMBER_WIDTH: f32 = 3.5 * REM;
const SHEET_MAX_WIDTH: f32 = 32. * REM;
const SHEET_TILE_SIZE: f32 = 6. * REM;
const SHEET_ICON_SIZE: f32 = 2.75 * REM;
const SHEET_LABEL_WIDTH: f32 = 7. * REM;
const NO_VALUE: &str = "—";

impl SearchPage {
    pub(crate) fn render_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let card = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.card);
        let Some(file) = self.file() else {
            return card
                .items_center()
                .justify_center()
                .text_size(px(TEXT_SM))
                .text_color(palette.muted_foreground)
                .child(t("search.preview.pick"))
                .into_any_element();
        };
        let loaded = self
            .loaded
            .as_ref()
            .filter(|loaded| loaded.path == file.path);
        let (body, is_truncated) = match loaded.map(|loaded| &loaded.preview) {
            Some(Ok(Preview::Text {
                lines,
                is_truncated,
            })) => (
                self.render_lines(
                    lines.len(),
                    loaded.and_then(|loaded| loaded.widest_line),
                    cx,
                ),
                *is_truncated,
            ),
            Some(Ok(Preview::Binary)) => (
                file_sheet(file, t("search.preview.noText"), &palette),
                false,
            ),
            Some(Err(code)) => (file_sheet(file, error_text(code), &palette), false),
            None => (
                file_sheet(file, t("search.preview.loading"), &palette),
                false,
            ),
        };
        let truncated = is_truncated.then(|| {
            div()
                .flex_shrink_0()
                .border_t_1()
                .border_color(palette.border)
                .px(px(REM))
                .py(px(0.5 * REM))
                .text_size(px(TEXT_XS))
                .text_color(palette.muted_foreground)
                .child(t("search.preview.truncated"))
        });

        let find_bar = self.render_find_bar(cx);

        card.child(self.render_preview_header(file, loaded, &palette, cx))
            .child(body)
            .children(find_bar)
            .children(truncated)
            .into_any_element()
    }

    fn render_preview_header(
        &self,
        file: &FoundFile,
        loaded: Option<&LoadedPreview>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let path: SharedString = file.path.clone().into();
        let line = self.line().map(|line| {
            div()
                .font_family(MONO_FONT)
                .text_color(palette.muted_foreground)
                .child(format!(":{line}"))
        });

        div()
            .flex()
            .h(px(CARD_HEADER_HEIGHT))
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .border_b_1()
            .border_color(palette.border)
            .pl(px(REM))
            .pr(px(0.25 * REM))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap(px(0.5 * REM))
                    .whitespace_nowrap()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .text_size(px(TEXT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .child(file.name.clone())
                            .children(line),
                    )
                    .child(
                        div()
                            .id("preview-folder")
                            .min_w_0()
                            .truncate()
                            .text_size(px(TEXT_XS))
                            .text_color(palette.muted_foreground)
                            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
                            .child(folder_of(&file.path).to_owned()),
                    ),
            )
            .child(self.favorite_button(file, palette, cx))
            .child(self.go_to_file(loaded, palette, cx))
    }

    fn favorite_button(
        &self,
        file: &FoundFile,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Button {
        let is_favorite = self
            .favorites
            .iter()
            .any(|favorite| favorite.path == file.path);
        let (icon, label_key) = if is_favorite {
            (
                Icon::new(IconName::StarFill).text_color(palette.primary_ink),
                "search.favorites.remove",
            )
        } else {
            (Icon::new(IconName::Star), "search.favorites.add")
        };

        Button::new("favorite")
            .ghost()
            .small()
            .icon(icon)
            .tooltip(t(label_key))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.toggle_favorite(cx)))
    }

    fn go_to_file(
        &self,
        loaded: Option<&LoadedPreview>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> DropdownButton {
        let preferred: Option<String> = cx.store().get(PREFERRED_EDITOR_KEY);
        let choices = preferring(
            loaded.map_or_else(Vec::new, |loaded| loaded.openers.clone()),
            preferred.as_deref(),
        );
        let missing: Vec<OpenerInfo> =
            loaded.map_or_else(Vec::new, |loaded| loaded.missing_editors.clone());
        let default = choices.first().copied();
        let label = default.map_or_else(
            || t("search.goToFile.button"),
            |opener| opener_label(opener.label_key),
        );
        let page = cx.entity().downgrade();
        let main = Button::new("open-default")
            .icon(Icon::new(IconName::SquareArrowOutUpRight))
            .label(label)
            .disabled(default.is_none())
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                if let Some(opener) = default {
                    page.open_with(&opener, window, cx);
                }
            }));
        let choices = OpenChoices {
            openers: choices,
            missing,
            preferred,
            line: self.line(),
            note_color: palette.muted_foreground,
        };
        let open_page = page.clone();
        let on_open: OpenHandler = Rc::new(move |opener, window, cx| {
            open_page
                .update(cx, |page, cx| page.open_with(opener, window, cx))
                .ok();
        });

        DropdownButton::new("go-to-file")
            .outline()
            .small()
            .flex_shrink_0()
            .menu_accessibility_label(t("search.goToFile.more"))
            .button(main)
            .dropdown_menu(move |menu, _, _| {
                let page = page.clone();
                open_with_menu(menu, &choices, &on_open).item(
                    PopupMenuItem::new(t("search.goToFile.copyPath"))
                        .icon(IconName::Copy)
                        .on_click(move |_, window, cx| {
                            page.update(cx, |page, cx| page.copy_path(window, cx)).ok();
                        }),
                )
            })
    }

    fn render_lines(
        &self,
        count: usize,
        widest_line: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lines = uniform_list(
            "preview-lines",
            count,
            cx.processor(|page, range: Range<usize>, _window, cx| {
                let palette = *cx.palette();
                let is_finding = page.is_finding(cx);
                range
                    .filter_map(|index| page.render_line(index, is_finding, &palette, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.preview_scroll)
        .with_width_from_item(widest_line)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .size_full()
        .py(px(0.5 * REM))
        .font_family(MONO_FONT)
        .text_size(px(TEXT_XS));

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(lines)
            .scrollbar(&self.preview_scroll, ScrollbarAxis::Both)
            .into_any_element()
    }

    /// While Find has a query, its matches take the place of the search's, and its current match makes the line
    /// the active one.
    fn render_line(
        &self,
        index: usize,
        is_finding: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(LoadedPreview {
            preview: Ok(Preview::Text { lines, .. }),
            ..
        }) = &self.loaded
        else {
            return None;
        };
        let text = lines.get(index)?;
        let number = index as u64 + 1;
        let (matches, active_line) = if is_finding {
            self.found_on_line(index, palette)
        } else {
            (self.hits_on_line(text, number, palette), self.line())
        };
        let colors = self
            .loaded
            .as_ref()
            .and_then(|loaded| loaded.colors.get(index))
            .map_or(&[][..], Vec::as_slice);
        let ranges: Vec<Range<usize>> = matches
            .iter()
            .cloned()
            .map(|(range, _)| range)
            .chain(colors.iter().map(|(range, _)| range.clone()))
            .collect();
        let (text, ranges) = expand_tabs(text, &ranges);
        let (match_ranges, color_ranges) = ranges.split_at(matches.len());
        let syntax = color_ranges.iter().zip(colors).map(|(range, (_, kind))| {
            let style = HighlightStyle {
                color: Some(kind.color(&palette.syntax)),
                ..Default::default()
            };
            (range.clone(), style)
        });
        let found = match_ranges
            .iter()
            .zip(&matches)
            .map(|(range, (_, background))| (range.clone(), match_style(*background)));
        let selected = self.preview_selected_on(index, text.len()).map(|range| {
            let style = HighlightStyle {
                background_color: Some(palette.primary.opacity(TINT_EMPHASIS)),
                ..Default::default()
            };
            (range, style)
        });
        let marks = combine_highlights(found, selected);
        let highlights = combine_highlights(syntax, marks).collect::<Vec<_>>();
        let styled = StyledText::new(text).with_highlights(highlights);
        let layout = styled.layout().clone();
        let dragged = layout.clone();

        Some(
            div()
                .flex()
                .w_full()
                .h(px(LINE_HEIGHT))
                .line_height(px(LINE_HEIGHT))
                .pr(px(REM))
                .on_mouse_move(cx.listener(move |page, event: &MouseMoveEvent, _, cx| {
                    let to = (index, byte_at(&dragged, event.position));
                    page.extend_preview_selection(to, event.pressed_button, cx)
                }))
                .when(active_line == Some(number), |row| row.bg(palette.selected))
                .child(
                    div()
                        .w(px(LINE_NUMBER_WIDTH))
                        .flex_shrink_0()
                        .pr(px(0.75 * REM))
                        .text_right()
                        .text_color(palette.muted_foreground)
                        .child(number.to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .whitespace_nowrap()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                                let at = (index, byte_at(&layout, event.position));
                                page.start_preview_selection(at, event.click_count, window, cx)
                            }),
                        )
                        .child(styled),
                )
                .into_any_element(),
        )
    }
}

impl SearchPage {
    fn hits_on_line(
        &self,
        text: &str,
        number: u64,
        palette: &Palette,
    ) -> Vec<(Range<usize>, Hsla)> {
        let hit = self
            .file()
            .and_then(|file| file.hits.iter().find(|hit| hit.line == number));

        hit.map_or_else(Vec::new, |hit| {
            byte_ranges(text, &hit.ranges)
                .into_iter()
                .map(|range| (range, palette.match_hit))
                .collect()
        })
    }

    /// Find's matches on the line counted from 0, and the line its current match is on, counted from 1.
    fn found_on_line(
        &self,
        index: usize,
        palette: &Palette,
    ) -> (Vec<(Range<usize>, Hsla)>, Option<u64>) {
        let Some(find) = &self.find else {
            return (Vec::new(), None);
        };
        let current_line = find.current_match().map(|found| found.line as u64 + 1);
        (find.on_line(index, palette), current_line)
    }
}

pub fn opener_label(label_key: &str) -> String {
    t(&format!("openers.{label_key}"))
}

/// A file with no text to show gets its kind, size and dates instead, centred in the space the text would take.
fn file_sheet(file: &FoundFile, note: String, palette: &Palette) -> AnyElement {
    let kind = file_kind_of(&file.name);
    let (background, color) = kind.tones(palette);
    let extension = extension_of(&file.name);
    let size = if file.size == UNKNOWN_SIZE {
        NO_VALUE.to_owned()
    } else {
        format_bytes(file.size)
    };
    let modified = if file.modified_ms > 0 {
        format_date(file.modified_ms as i64)
    } else {
        NO_VALUE.to_owned()
    };
    let badge = (!extension.is_empty()).then(|| {
        div()
            .absolute()
            .bottom(px(-0.5 * REM))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .max_w(px(5. * REM))
                    .truncate()
                    .rounded(px(0.375 * REM))
                    .border_1()
                    .border_color(color)
                    .bg(palette.card)
                    .px(px(0.5 * REM))
                    .font_family(MONO_FONT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(TEXT_XS))
                    .child(extension.to_uppercase()),
            )
    });
    let facts = [
        (t("search.preview.folder"), folder_of(&file.path).to_owned()),
        (t("search.preview.size"), size.clone()),
        (t("search.preview.modified"), modified),
    ];
    let last = facts.len() - 1;

    div()
        .flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .p(px(1.5 * REM))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(REM))
                .w_full()
                .max_w(px(SHEET_MAX_WIDTH))
                .text_size(px(TEXT_SM))
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(SHEET_TILE_SIZE))
                        .rounded(px(1.5 * REM))
                        .bg(background)
                        .text_color(color)
                        .child(Icon::new(kind.icon()).size(px(SHEET_ICON_SIZE)))
                        .children(badge),
                )
                .child(
                    div()
                        .mt(px(0.5 * REM))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(0.125 * REM))
                        .max_w_full()
                        .text_center()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(TEXT_LG))
                                .child(file.name.clone()),
                        )
                        .child(
                            div()
                                .text_color(palette.muted_foreground)
                                .child(format!("{} · {size}", t(kind.label_key()))),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .rounded(px(0.75 * REM))
                        .border_1()
                        .border_color(palette.border)
                        .children(
                            facts
                                .into_iter()
                                .enumerate()
                                .map(|(index, (label, value))| {
                                    div()
                                        .flex()
                                        .when(index < last, |row| {
                                            row.border_b_1().border_color(palette.border)
                                        })
                                        .child(
                                            div()
                                                .w(px(SHEET_LABEL_WIDTH))
                                                .flex_shrink_0()
                                                .px(px(REM))
                                                .py(px(0.625 * REM))
                                                .text_color(palette.muted_foreground)
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .px(px(REM))
                                                .py(px(0.625 * REM))
                                                .child(value),
                                        )
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(TEXT_XS))
                        .text_color(palette.muted_foreground)
                        .child(note),
                ),
        )
        .into_any_element()
}
