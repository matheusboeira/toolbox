use gpui::{Anchor, FontWeight, ParentElement as _, Styled as _, div, px};
use gpui_component::{Icon, button::Button, kbd::Kbd, popover::Popover};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, REM};

/// The keys as they read on the keyboard, and the `search.shortcuts.actions` key of what they do.
type Shortcut = (&'static [&'static str], &'static str);

/// shortcut: no Ctrl+K row, the GPUI prototype has no command palette yet. Add it with the palette.
const SHORTCUT_GROUPS: &[(&str, &[Shortcut])] = &[
    (
        "search",
        &[
            (&["Ctrl", "L"], "focus"),
            (&["↓"], "history"),
            (&["Tab"], "accept"),
            (&["Ctrl", "Enter"], "openFavorite"),
        ],
    ),
    (
        "results",
        &[
            (&["↑", "↓"], "move"),
            (&["PgUp", "PgDn"], "jump"),
            (&["Enter"], "open"),
        ],
    ),
    ("preview", &[(&["Ctrl", "F"], "find")]),
];

const HELP_WIDTH: f32 = 20. * REM;
const HELP_GAP: f32 = 8.;
const TEXT_XS: f32 = 0.75 * REM;

/// The "?" button beside the modes, with the page's shortcuts below it.
pub fn shortcuts_help() -> Popover {
    Popover::new("search-shortcuts")
        .anchor(Anchor::TopRight)
        .offset(px(HELP_GAP))
        .trigger(
            Button::new("shortcuts-toggle")
                .outline()
                .icon(Icon::new(IconName::CircleQuestionMark))
                .tooltip(t("shortcuts.title")),
        )
        .content(|_, _, cx| {
            let palette = *cx.palette();
            div()
                .flex()
                .flex_col()
                .gap(px(0.75 * REM))
                .w(px(HELP_WIDTH))
                .text_size(px(TEXT_XS))
                .children(SHORTCUT_GROUPS.iter().map(|(group, shortcuts)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(0.25 * REM))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.muted_foreground)
                                .child(t(&format!("search.shortcuts.groups.{group}"))),
                        )
                        .children(shortcuts.iter().map(|(keys, action)| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(0.75 * REM))
                                .child(
                                    div()
                                        .truncate()
                                        .child(t(&format!("search.shortcuts.actions.{action}"))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_shrink_0()
                                        .gap(px(0.25 * REM))
                                        .children(keys.iter().map(|key| Kbd::label(*key))),
                                )
                        }))
                }))
        })
}
