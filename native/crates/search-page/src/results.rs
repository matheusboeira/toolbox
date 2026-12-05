use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, ClickEvent, Context, FontWeight, HighlightStyle,
    Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, div, list,
    prelude::FluentBuilder as _, px, relative,
};
use gpui_component::{Icon, scroll::ScrollableElement as _, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_core::search::{FoundFile, LineHit};
use toolbox_i18n::{error_text, format_bytes, t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TINT_STRONG};

use crate::{
    favorites::UNKNOWN_SIZE,
    kind::{extension_of, file_kind_of},
    page::SearchPage,
    rows::{byte_ranges, expand_tabs, place_of},
};

pub(crate) const CARD_RADIUS: f32 = 0.875 * REM;
pub(crate) const CARD_HEADER_HEIGHT: f32 = 2.5 * REM;
const ROW_RADIUS: f32 = 0.5 * REM;
const BADGE_SIZE: f32 = 1.75 * REM;
const BADGE_TEXT: f32 = 0.625 * REM;
const MAX_BADGE_LETTERS: usize = 4;
const HIT_INDENT: f32 = 3. * REM;
const HIT_NUMBER_WIDTH: f32 = 2. * REM;
const OPEN_BUTTON_SIZE: f32 = 1.75 * REM;
const PROGRESS_HEIGHT: f32 = 2.;
const PROGRESS_SWEEP: Duration = Duration::from_millis(1100);
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_XS_LINE: f32 = REM;
const TEXT_SM: f32 = 0.875 * REM;
const TEXT_SM_LINE: f32 = 1.25 * REM;

impl SearchPage {
    pub(crate) fn render_results(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let card = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.card)
            .children(self.search.is_searching.then(|| progress_bar(&palette)))
            .child(
                div()
                    .flex()
                    .h(px(CARD_HEADER_HEIGHT))
                    .flex_shrink_0()
                    .min_w_0()
                    .items_center()
                    .gap(px(0.5 * REM))
                    .px(px(REM))
                    .border_b_1()
                    .border_color(palette.border)
                    .text_size(px(TEXT_XS))
                    .text_color(palette.muted_foreground)
                    .child(self.render_summary(&palette)),
            );
        if self.rows.is_empty() {
            let message = if self.search.is_searching {
                "search.results.empty.searching"
            } else {
                "search.results.empty.nothingFound"
            };
            return card.child(
                div()
                    .p(px(2.5 * REM))
                    .text_center()
                    .text_size(px(TEXT_SM))
                    .text_color(palette.muted_foreground)
                    .child(t(message)),
            );
        }

        let page = cx.entity().downgrade();
        let rows = list(self.list.clone(), move |index, _window, cx| {
            page.upgrade().map_or_else(
                || div().into_any_element(),
                |page| page.update(cx, |page, cx| page.render_row(index, cx)),
            )
        })
        .size_full()
        .p(px(0.375 * REM));

        card.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(rows)
                .vertical_scrollbar(&self.list),
        )
    }

    fn render_summary(&self, palette: &Palette) -> impl IntoElement {
        if let Some(code) = &self.search.error {
            return div()
                .text_color(palette.destructive)
                .child(error_text(code))
                .into_any_element();
        }
        let files = self.search.files.len();
        let hits: usize = self.search.files.iter().map(|file| file.hits.len()).sum();
        let roots: SharedString = self.searched_roots.join("\n").into();
        let elapsed = if self.search.is_searching {
            Some(t("search.results.searching"))
        } else {
            self.search.summary.as_ref().map(|summary| {
                t_with(
                    "search.results.elapsed",
                    &[("milliseconds", (summary.elapsed_ms as usize).into())],
                )
            })
        };
        let truncated = self
            .search
            .summary
            .as_ref()
            .filter(|summary| summary.is_truncated)
            .map(|_| {
                div()
                    .id("truncated")
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(0.25 * REM))
                    .tooltip(|window, cx| {
                        Tooltip::new(t("search.results.truncatedHint")).build(window, cx)
                    })
                    .child(Icon::new(IconName::Info).size(px(TEXT_SM)).flex_shrink_0())
                    .child(div().truncate().child(t_with(
                        "search.results.truncated",
                        &[("count", files.into())],
                    )))
            });

        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(0.5 * REM))
            .whitespace_nowrap()
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.foreground)
                    .child(files.to_string()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .child(t_with("search.results.files", &[("count", files.into())])),
            )
            .when(hits > 0, |line| {
                line.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(t_with("search.results.matches", &[("count", hits.into())])),
                )
            })
            .child(
                div()
                    .id("searched-folders")
                    .min_w_0()
                    .truncate()
                    .tooltip(move |window, cx| Tooltip::new(roots.clone()).build(window, cx))
                    .child(t_with(
                        "search.results.folders",
                        &[("count", self.searched_roots.len().into())],
                    )),
            )
            .children(truncated)
            .child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .pl(px(0.5 * REM))
                    .font_family(MONO_FONT)
                    .children(elapsed),
            )
            .into_any_element()
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = *cx.palette();
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let Some(file) = self.search.files.get(row.file_index) else {
            return div().into_any_element();
        };
        let is_selected = index == self.selected;
        let base = div()
            .id(index)
            .flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap(px(0.75 * REM))
            .rounded(px(ROW_RADIUS))
            .map(|row| {
                if is_selected {
                    row.bg(palette.selected)
                } else {
                    row.hover(|row| row.bg(palette.accent))
                }
            })
            .on_click(cx.listener(move |page, event: &ClickEvent, window, cx| {
                if event.click_count() >= 2 {
                    page.open_row(index, window, cx);
                } else {
                    page.select(index, cx);
                }
            }));

        match row.hit_index.and_then(|hit| file.hits.get(hit)) {
            Some(hit) => base
                .py(px(0.125 * REM))
                .pr(px(0.5 * REM))
                .pl(px(HIT_INDENT))
                .font_family(MONO_FONT)
                .text_size(px(TEXT_XS))
                .line_height(px(TEXT_XS_LINE))
                .child(
                    div()
                        .w(px(HIT_NUMBER_WIDTH))
                        .flex_shrink_0()
                        .text_right()
                        .text_color(palette.muted_foreground)
                        .child(hit.line.to_string()),
                )
                .child(div().min_w_0().truncate().child(hit_text(hit, &palette)))
                .into_any_element(),
            None => self.render_file_row(base, file, is_selected, index, &palette, cx),
        }
    }

    fn render_file_row(
        &self,
        base: gpui::Stateful<gpui::Div>,
        file: &FoundFile,
        is_selected: bool,
        index: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = place_of(&file.path, &self.searched_roots);
        let path: SharedString = file.path.clone().into();
        let aside = if file.hits.is_empty() {
            div()
                .flex_shrink_0()
                .text_size(px(TEXT_XS))
                .text_color(palette.muted_foreground)
                .child(shown_size(file.size))
        } else {
            div()
                .flex_shrink_0()
                .rounded_full()
                .bg(palette.muted)
                .px(px(0.5 * REM))
                .py(px(0.125 * REM))
                .font_family(MONO_FONT)
                .text_size(px(TEXT_XS))
                .text_color(palette.muted_foreground)
                .child(file.hits.len().to_string())
        };
        let group: SharedString = format!("file-row-{index}").into();
        let open_label = t("search.results.open");
        let open_button = div()
            .id(SharedString::from(format!("open-{index}")))
            .absolute()
            .right(px(0.5 * REM))
            .flex()
            .items_center()
            .justify_center()
            .size(px(OPEN_BUTTON_SIZE))
            .rounded(px(ROW_RADIUS))
            .text_color(palette.muted_foreground)
            .hover(|button| button.bg(palette.accent).text_color(palette.foreground))
            .when(!is_selected, |button| {
                button
                    .invisible()
                    .group_hover(group.clone(), |style| style.visible())
            })
            .tooltip(move |window, cx| Tooltip::new(open_label.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                page.open_row(index, window, cx);
            }))
            .child(Icon::new(IconName::ExternalLink).size(px(REM)));
        let folder_line = div()
            .id(SharedString::from(format!("folder-{index}")))
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(0.375 * REM))
            .text_size(px(TEXT_XS))
            .line_height(px(TEXT_XS_LINE))
            .text_color(palette.muted_foreground)
            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
            .children(place.root_name.map(|name| {
                div()
                    .flex_shrink_0()
                    .rounded(px(0.375 * REM))
                    .bg(palette.muted)
                    .px(px(0.375 * REM))
                    .line_height(px(REM))
                    .child(name)
            }))
            .child(div().truncate().child(place.folder));

        div()
            .group(group)
            .relative()
            .flex()
            .w_full()
            .items_center()
            .child(
                base.px(px(0.5 * REM))
                    .py(px(0.375 * REM))
                    .pr(px(2.75 * REM))
                    .child(file_badge(&file.name, palette))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(TEXT_SM_LINE))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(file.name.clone()),
                            )
                            .child(folder_line),
                    )
                    .child(aside),
            )
            .child(open_button)
            .into_any_element()
    }
}

fn progress_bar(palette: &Palette) -> impl IntoElement {
    let primary = palette.primary;

    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(PROGRESS_HEIGHT))
        .overflow_hidden()
        .bg(primary.opacity(TINT_STRONG))
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(1. / 3.))
                .bg(primary)
                .with_animation(
                    "search-progress",
                    Animation::new(PROGRESS_SWEEP).repeat(),
                    |bar, delta| bar.left(relative(-1. / 3. + delta * 4. / 3.)),
                ),
        )
}

pub(crate) fn shown_size(size: u64) -> String {
    if size == UNKNOWN_SIZE {
        String::new()
    } else {
        format_bytes(size)
    }
}

pub(crate) fn file_badge(name: &str, palette: &Palette) -> impl IntoElement {
    let (background, color) = file_kind_of(name).tones(palette);
    let extension = extension_of(name);
    let letters: String = if extension.is_empty() {
        "file".to_owned()
    } else {
        extension.chars().take(MAX_BADGE_LETTERS).collect()
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(BADGE_SIZE))
        .rounded(px(ROW_RADIUS))
        .bg(background)
        .text_color(color)
        .font_family(MONO_FONT)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(BADGE_TEXT))
        .child(letters.to_uppercase())
}

/// The matched line without its indent, its matches tinted.
fn hit_text(hit: &LineHit, palette: &Palette) -> StyledText {
    let indent = hit.text.len() - hit.text.trim_start().len();
    let ranges = byte_ranges(&hit.text, &hit.ranges)
        .into_iter()
        .filter(|range| range.start >= indent)
        .map(|range| range.start - indent..range.end - indent)
        .collect::<Vec<_>>();
    let (text, ranges) = expand_tabs(&hit.text[indent..], &ranges);
    let highlights = ranges
        .into_iter()
        .map(|range| (range, match_style(palette.match_hit)))
        .collect::<Vec<_>>();

    StyledText::new(text).with_highlights(highlights)
}

pub(crate) fn match_style(color: Hsla) -> HighlightStyle {
    HighlightStyle {
        background_color: Some(color),
        ..Default::default()
    }
}
