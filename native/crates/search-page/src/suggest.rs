use std::{collections::HashSet, path::Path};

use gpui::{
    AnyElement, ClickEvent, Context, Div, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    deferred, div, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    kbd::Kbd,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM};

use crate::{
    bar::mode_icon,
    favorites::{FAVORITES_KEY, FavoriteFile, matching_favorites, toggle_favorite},
    page::SearchPage,
    recent::{
        RECENT_KEY, RecentSearch, clear_unpinned, ghost_suggestion, matching_searches, toggle_pin,
    },
    results::file_badge,
    rows::folder_of,
};

const LIST_GAP: f32 = 0.5 * REM;
const LIST_MAX_HEIGHT: f32 = 32. * REM;
const LIST_RADIUS: f32 = 0.5 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;
const ACTION_ICON_SIZE: f32 = 0.875 * REM;
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_SM: f32 = 0.875 * REM;
/// Where the field's text starts: its border, padding, search icon and the gap after it, measured on the window.
const FIELD_TEXT_LEFT: f32 = 33.;
/// Room the option toggles take at the field's right end.
const FIELD_TOGGLES_WIDTH: f32 = 6. * REM;

/// A row of the open list: the favorites come first, then the searches.
enum Suggestion<'page> {
    Favorite(&'page FavoriteFile),
    Search(&'page RecentSearch),
}

impl SearchPage {
    fn suggestions(&self, text: &str) -> Vec<Suggestion<'_>> {
        let favorites = matching_favorites(&self.favorites, text)
            .into_iter()
            .map(Suggestion::Favorite);
        let searches = matching_searches(&self.recent, text)
            .into_iter()
            .map(Suggestion::Search);

        favorites.chain(searches).collect()
    }

    pub(crate) fn is_suggesting(&self, cx: &gpui::App) -> bool {
        self.is_suggestions_open && !self.suggestions(&self.text(cx)).is_empty()
    }

    /// The recent search that goes on from the typed text, while the list is closed.
    pub(crate) fn ghost_search(&self, cx: &gpui::App) -> Option<RecentSearch> {
        if self.is_suggesting(cx) {
            return None;
        }

        ghost_suggestion(&self.recent, &self.text(cx)).cloned()
    }

    /// ↓ in the empty field: the list opens on its first row.
    pub(crate) fn open_history(&mut self, cx: &mut Context<Self>) {
        self.is_suggestions_open = true;
        self.highlighted = Some(0);
        self.check_favorites(cx);
        cx.notify();
    }

    pub(crate) fn close_suggestions(&mut self, cx: &mut Context<Self>) {
        self.is_suggestions_open = false;
        self.highlighted = None;
        cx.notify();
    }

    /// Marks the favorites whose file is gone, looking them up off the main thread.
    fn check_favorites(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<String> = self
            .favorites
            .iter()
            .map(|favorite| favorite.path.clone())
            .collect();
        let checking = cx.background_executor().spawn(async move {
            paths
                .into_iter()
                .filter(|path| Path::new(path).exists())
                .collect::<HashSet<_>>()
        });
        self.existing_task = Some(cx.spawn(async move |page, cx| {
            let existing = checking.await;
            page.update(cx, |page, cx| {
                page.existing = Some(existing);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(crate) fn move_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.suggestions(&self.text(cx)).len();
        let next = self
            .highlighted
            .map_or(0, |current| current.saturating_add_signed(step));
        self.highlighted = Some(next.min(count.saturating_sub(1)));
        cx.notify();
    }

    /// Enter on the list: views the favorite (opens it with Ctrl) or runs the search. False when no row is on.
    pub(crate) fn pick_highlighted(
        &mut self,
        is_opening: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let text = self.text(cx);
        let picked = self.highlighted.and_then(|index| {
            match self.suggestions(&text).into_iter().nth(index)? {
                Suggestion::Favorite(favorite) => Some(Ok(favorite.clone())),
                Suggestion::Search(search) => Some(Err(search.clone())),
            }
        });
        match picked {
            Some(Ok(favorite)) if is_opening => self.open_favorite_from_list(&favorite, window, cx),
            Some(Ok(favorite)) => self.view_favorite_from_list(&favorite, window, cx),
            Some(Err(search)) => self.pick_search_from_list(&search, window, cx),
            None => return false,
        }
        true
    }

    fn view_favorite_from_list(
        &mut self,
        favorite: &FavoriteFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_suggestions(cx);
        self.view_favorite(favorite, window, cx);
    }

    fn open_favorite_from_list(
        &mut self,
        favorite: &FavoriteFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_suggestions(cx);
        self.open_favorite(favorite, window, cx);
    }

    pub(crate) fn pick_search_from_list(
        &mut self,
        search: &RecentSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_suggestions(cx);
        self.pick_recent(search, window, cx);
    }

    fn remove_favorite(&mut self, favorite: &FavoriteFile, cx: &mut Context<Self>) {
        self.favorites = toggle_favorite(&self.favorites, &favorite.path, &favorite.name);
        self.save(FAVORITES_KEY, &self.favorites, cx);
        self.settle_highlight(cx);
    }

    fn change_recent(&mut self, recent: Vec<RecentSearch>, cx: &mut Context<Self>) {
        self.recent = recent;
        self.save(RECENT_KEY, &self.recent, cx);
        self.settle_highlight(cx);
    }

    fn settle_highlight(&mut self, cx: &mut Context<Self>) {
        let count = self.suggestions(&self.text(cx)).len();
        self.highlighted = self
            .highlighted
            .filter(|_| count > 0)
            .map(|index| index.min(count - 1));
        cx.notify();
    }

    /// The rest of the ghost search, greyed after the typed text, with the key that takes it.
    pub(crate) fn render_ghost(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = *cx.palette();
        let text = self.text(cx);
        let rest = self.ghost_search(cx)?.text.get(text.len()..)?.to_owned();

        Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(FIELD_TEXT_LEFT))
                .right(px(FIELD_TOGGLES_WIDTH))
                .flex()
                .items_center()
                .gap(px(0.5 * REM))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(TEXT_SM))
                .child(
                    div()
                        .flex()
                        .child(div().invisible().child(text))
                        .child(div().text_color(palette.muted_foreground).child(rest)),
                )
                .child(Kbd::label("Tab").outline()),
        )
    }

    /// The open list under the field, painted over the page below it.
    pub(crate) fn render_suggestions(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.is_suggesting(cx) {
            return None;
        }
        let palette = *cx.palette();
        let text = self.text(cx);
        let suggestions = self.suggestions(&text);
        let favorite_count = suggestions
            .iter()
            .filter(|row| matches!(row, Suggestion::Favorite(_)))
            .count();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, suggestion) in suggestions.iter().enumerate() {
            if index == 0 && favorite_count > 0 {
                rows.push(section_title(t("search.favorites.title"), &palette).into_any_element());
            }
            if index == favorite_count {
                rows.push(self.searches_title(&palette, cx).into_any_element());
            }
            let row = match suggestion {
                Suggestion::Favorite(favorite) => {
                    self.favorite_suggestion(index, favorite, &palette, cx)
                }
                Suggestion::Search(search) => self.search_suggestion(index, search, &palette, cx),
            };
            rows.push(row);
        }

        Some(deferred(
            div()
                .id("suggestions")
                .occlude()
                .absolute()
                .top_full()
                .left_0()
                .right_0()
                .mt(px(LIST_GAP))
                .flex()
                .flex_col()
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .rounded(px(LIST_RADIUS))
                .border_1()
                .border_color(palette.border)
                .bg(palette.popover)
                .text_color(palette.foreground)
                .p(px(0.25 * REM))
                .shadow_md()
                .children(rows),
        ))
    }

    fn searches_title(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py(px(0.125 * REM))
            .pr(px(0.125 * REM))
            .pl(px(0.5 * REM))
            .child(
                div()
                    .text_size(px(TEXT_XS))
                    .text_color(palette.muted_foreground)
                    .child(t("search.recent.searches")),
            )
            .child(
                Button::new("recent-clear")
                    .ghost()
                    .xsmall()
                    .label(t("search.recent.clear"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.change_recent(clear_unpinned(&page.recent), cx)
                    })),
            )
    }

    fn favorite_suggestion(
        &self,
        index: usize,
        favorite: &FavoriteFile,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_missing = self
            .existing
            .as_ref()
            .is_some_and(|existing| !existing.contains(&favorite.path));
        let place = if is_missing {
            t("search.favorites.missing")
        } else {
            folder_of(&favorite.path).to_owned()
        };
        let (viewed, opened, removed) = (favorite.clone(), favorite.clone(), favorite.clone());
        let actions = [
            (
                row_action(
                    ("open", index),
                    IconName::ExternalLink,
                    t("search.favorites.openShortcut"),
                    None,
                )
                .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                    page.open_favorite_from_list(&opened, window, cx)
                })),
                false,
            ),
            (
                row_action(
                    ("remove", index),
                    IconName::X,
                    t_with(
                        "search.favorites.removeNamed",
                        &[("name", favorite.name.as_str().into())],
                    ),
                    None,
                )
                .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                    page.remove_favorite(&removed, cx)
                })),
                false,
            ),
        ];
        let name_color = if is_missing {
            palette.muted_foreground
        } else {
            palette.foreground
        };
        let path: SharedString = favorite.path.clone().into();

        let pick = pick_area(index)
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.view_favorite_from_list(&viewed, window, cx)
            }))
            .child(file_badge(&favorite.name, palette))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .text_color(name_color)
                    .when(is_missing, |name| name.line_through())
                    .child(div().truncate().child(favorite.name.clone()))
                    .child(
                        div()
                            .id(("favorite-path", index))
                            .truncate()
                            .text_size(px(TEXT_XS))
                            .text_color(palette.muted_foreground)
                            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
                            .child(place),
                    ),
            );

        self.suggestion_row(index, palette, pick, actions)
            .into_any_element()
    }

    fn search_suggestion(
        &self,
        index: usize,
        search: &RecentSearch,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (picked, pinned, removed) = (search.clone(), search.clone(), search.clone());
        let pin_key = if search.is_pinned {
            "search.recent.unpin"
        } else {
            "search.recent.pin"
        };
        let name = [("name", search.text.as_str().into())];
        let pin_color = search.is_pinned.then_some(palette.primary_ink);
        let pin_icon = if search.is_pinned {
            IconName::StarFill
        } else {
            IconName::Star
        };
        let actions = [
            (
                row_action(("pin", index), pin_icon, t_with(pin_key, &name), pin_color).on_click(
                    cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.change_recent(toggle_pin(&page.recent, &pinned), cx)
                    }),
                ),
                search.is_pinned,
            ),
            (
                row_action(
                    ("forget", index),
                    IconName::X,
                    t_with("search.recent.remove", &name),
                    None,
                )
                .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                    let kept = page
                        .recent
                        .iter()
                        .filter(|kept| **kept != removed)
                        .cloned()
                        .collect();
                    page.change_recent(kept, cx)
                })),
                false,
            ),
        ];
        let pick = pick_area(index)
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.pick_search_from_list(&picked, window, cx)
            }))
            .child(
                Icon::new(mode_icon(search.mode))
                    .size(px(REM))
                    .text_color(palette.muted_foreground),
            )
            .child(
                div()
                    .truncate()
                    .font_family(MONO_FONT)
                    .child(search.text.clone()),
            )
            .child(
                div()
                    .ml_auto()
                    .flex_shrink_0()
                    .text_size(px(TEXT_XS))
                    .text_color(palette.muted_foreground)
                    .child(t(&format!("search.modes.{}", search.mode.key()))),
            );

        self.suggestion_row(index, palette, pick, actions)
            .into_any_element()
    }

    /// A row: the part that picks it, then its actions, which show on hover unless they are on.
    fn suggestion_row(
        &self,
        index: usize,
        palette: &Palette,
        pick: gpui::Stateful<Div>,
        actions: [(Button, bool); 2],
    ) -> Div {
        let group: SharedString = format!("suggestion-{index}").into();
        let is_highlighted = self.highlighted == Some(index);

        div()
            .group(group.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .rounded(px(ROW_RADIUS))
            .hover(|row| row.bg(palette.accent))
            .when(is_highlighted, |row| row.bg(palette.accent))
            .child(pick)
            .child(
                div()
                    .mr(px(0.25 * REM))
                    .flex()
                    .gap(px(0.125 * REM))
                    .children(actions.into_iter().map(|(button, is_on)| {
                        div()
                            .when(!is_on, |action| {
                                action
                                    .invisible()
                                    .group_hover(group.clone(), |style| style.visible())
                            })
                            .child(button)
                    })),
            )
    }
}

fn section_title(title: String, palette: &Palette) -> Div {
    div()
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .text_size(px(TEXT_XS))
        .text_color(palette.muted_foreground)
        .child(title)
}

fn pick_area(index: usize) -> gpui::Stateful<Div> {
    div()
        .id(("pick", index))
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(0.625 * REM))
        .px(px(0.5 * REM))
        .py(px(0.375 * REM))
        .text_size(px(TEXT_SM))
}

fn row_action(
    id: (&'static str, usize),
    icon: IconName,
    label: String,
    color: Option<Hsla>,
) -> Button {
    let icon = Icon::new(icon)
        .size(px(ACTION_ICON_SIZE))
        .when_some(color, |icon, color| icon.text_color(color));

    Button::new(id).ghost().xsmall().icon(icon).tooltip(label)
}
