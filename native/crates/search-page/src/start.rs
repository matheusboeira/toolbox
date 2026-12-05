use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{Icon, tooltip::Tooltip};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM};

use crate::{
    bar::mode_icon,
    favorites::FavoriteFile,
    page::SearchPage,
    recent::RecentSearch,
    results::{CARD_RADIUS, file_badge},
    rows::folder_of,
};

const CARD_GAP: f32 = REM;
const HEADER_HEIGHT: f32 = 2.75 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const MODE_TILE_SIZE: f32 = 1.75 * REM;
const EMPTY_TILE_SIZE: f32 = 2.75 * REM;
const EMPTY_MAX_WIDTH: f32 = 18. * REM;
const OPEN_BUTTON_SIZE: f32 = 1.75 * REM;
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_SM: f32 = 0.875 * REM;

/// The `title`, empty-state title and hint of one start card.
struct CardText {
    title: String,
    empty_title: &'static str,
    empty_hint: &'static str,
}

impl SearchPage {
    /// What the page shows before a search: where to start again.
    pub(crate) fn render_start(&self, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let searches: Vec<AnyElement> = self
            .recent
            .iter()
            .enumerate()
            .map(|(index, search)| self.recent_row(index, search, &palette, cx))
            .collect();
        let favorites: Vec<AnyElement> = self
            .favorites
            .iter()
            .enumerate()
            .map(|(index, favorite)| self.favorite_row(index, favorite, &palette, cx))
            .collect();
        let favorite_count = (!self.favorites.is_empty()).then(|| self.favorites.len().to_string());

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(CARD_GAP))
            .child(start_card(
                ("start-searches", IconName::RotateCcwClock, None),
                CardText {
                    title: t("search.recent.searches"),
                    empty_title: "search.start.noSearches",
                    empty_hint: "search.start.searchesHint",
                },
                searches,
                &palette,
            ))
            .child(start_card(
                ("start-favorites", IconName::Star, favorite_count),
                CardText {
                    title: t("search.favorites.title"),
                    empty_title: "search.start.noFavorites",
                    empty_hint: "search.start.favoritesHint",
                },
                favorites,
                &palette,
            ))
    }

    fn recent_row(
        &self,
        index: usize,
        search: &RecentSearch,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode_name = t(&format!("search.modes.{}", search.mode.key()));
        let title: SharedString = format!("{} · {mode_name}", search.text).into();
        let picked = search.clone();
        let pin = search.is_pinned.then(|| {
            Icon::new(IconName::StarFill)
                .size(px(0.875 * REM))
                .text_color(palette.primary_ink)
                .flex_shrink_0()
        });

        start_row(
            SharedString::from(format!("recent-{index}")),
            title,
            palette,
        )
        .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
            page.pick_recent(&picked, window, cx)
        }))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(MODE_TILE_SIZE))
                .rounded(px(ROW_RADIUS))
                .bg(palette.muted)
                .text_color(palette.muted_foreground)
                .child(Icon::new(mode_icon(search.mode)).size(px(0.875 * REM))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_family(MONO_FONT)
                        .child(search.text.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(TEXT_XS))
                        .text_color(palette.muted_foreground)
                        .child(mode_name),
                ),
        )
        .children(pin)
        .into_any_element()
    }

    fn favorite_row(
        &self,
        index: usize,
        favorite: &FavoriteFile,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group: SharedString = format!("favorite-{index}").into();
        let viewed = favorite.clone();
        let opened = favorite.clone();
        let open_label = t("search.favorites.open");
        let open_button = div()
            .id(SharedString::from(format!("favorite-open-{index}")))
            .absolute()
            .right(px(0.5 * REM))
            .flex()
            .items_center()
            .justify_center()
            .size(px(OPEN_BUTTON_SIZE))
            .rounded(px(ROW_RADIUS))
            .text_color(palette.muted_foreground)
            .invisible()
            .group_hover(group.clone(), |style| style.visible())
            .hover(|button| button.bg(palette.accent).text_color(palette.foreground))
            .tooltip(move |window, cx| Tooltip::new(open_label.clone()).build(window, cx))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.open_favorite(&opened, window, cx)
            }))
            .child(Icon::new(IconName::ExternalLink).size(px(REM)));

        div()
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .child(
                start_row(group, favorite.path.clone().into(), palette)
                    .flex_1()
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.view_favorite(&viewed, window, cx)
                    }))
                    .child(file_badge(&favorite.name, palette))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .pr(px(2. * REM))
                            .child(div().truncate().child(favorite.name.clone()))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(TEXT_XS))
                                    .text_color(palette.muted_foreground)
                                    .child(folder_of(&favorite.path).to_owned()),
                            ),
                    ),
            )
            .child(open_button)
            .into_any_element()
    }
}

fn start_card(
    (id, icon, aside): (&'static str, IconName, Option<String>),
    text: CardText,
    rows: Vec<AnyElement>,
    palette: &Palette,
) -> Div {
    let body = div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(1.))
        .p(px(0.375 * REM))
        .overflow_y_scroll();
    let body = if rows.is_empty() {
        body.child(empty_card(icon, &text, palette))
    } else {
        body.children(rows)
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(palette.border)
        .bg(palette.card)
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .h(px(HEADER_HEIGHT))
                .items_center()
                .gap(px(0.5 * REM))
                .px(px(REM))
                .border_b_1()
                .border_color(palette.border)
                .text_size(px(TEXT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    Icon::new(icon)
                        .size(px(REM))
                        .text_color(palette.muted_foreground),
                )
                .child(text.title)
                .children(aside.map(|aside| {
                    div()
                        .ml_auto()
                        .font_weight(FontWeight::NORMAL)
                        .text_size(px(TEXT_XS))
                        .text_color(palette.muted_foreground)
                        .child(aside)
                })),
        )
        .child(body)
}

fn empty_card(icon: IconName, text: &CardText, palette: &Palette) -> Div {
    div()
        .m_auto()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(0.25 * REM))
        .max_w(px(EMPTY_MAX_WIDTH))
        .px(px(1.5 * REM))
        .py(px(2.5 * REM))
        .text_center()
        .text_size(px(TEXT_SM))
        .text_color(palette.muted_foreground)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .mb(px(0.5 * REM))
                .size(px(EMPTY_TILE_SIZE))
                .rounded(px(0.75 * REM))
                .bg(palette.muted)
                .child(Icon::new(icon).size(px(1.25 * REM))),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.foreground)
                .child(t(text.empty_title)),
        )
        .child(t(text.empty_hint))
}

fn start_row(id: SharedString, title: SharedString, palette: &Palette) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .min_w_0()
        .items_center()
        .gap(px(0.625 * REM))
        .rounded(px(ROW_RADIUS))
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .text_size(px(TEXT_SM))
        .hover(|row| row.bg(palette.accent))
        .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
}
