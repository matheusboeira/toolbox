use gpui::{Anchor, FontWeight, ParentElement as _, Styled as _, div, px};
use gpui_component::{Icon, button::Button, kbd::Kbd, popover::Popover};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, REM};

/// The keys as they read on the keyboard, and the `debugger.shortcuts.actions` key of what they do.
type Shortcut = (&'static [&'static str], &'static str);

/// shortcut: only the keys the GPUI prototype handles so far; add each with its feature (search in code, edits…).
const SHORTCUT_GROUPS: &[(&str, &[Shortcut])] = &[
    (
        "run",
        &[
            (&["F5"], "resume"),
            (&["F10"], "stepOver"),
            (&["F11"], "stepInto"),
            (&["Shift", "F11"], "stepOut"),
            (&["Shift", "click"], "switchBreakpoint"),
            (&["Ctrl", "F8"], "activateBreakpoints"),
        ],
    ),
    (
        "navigate",
        &[
            (&["Ctrl", "P"], "quickOpen"),
            (&["Ctrl", "F"], "filterFiles"),
            (&["Ctrl", "Shift", "F"], "searchCode"),
            (&["Alt", "←"], "back"),
            (&["Alt", "→"], "forward"),
            (&["doubleClick"], "pinTab"),
            (&["Ctrl", "W"], "closeTab"),
        ],
    ),
];

/// Words in the keys list that are actions, not keys, and read translated.
const MOUSE_KEYS: &[&str] = &["click", "doubleClick"];

const HELP_WIDTH: f32 = 22. * REM;
const HELP_GAP: f32 = 8.;
const TEXT_XS: f32 = 0.75 * REM;

fn key_label(key: &str) -> String {
    if MOUSE_KEYS.contains(&key) {
        return t(&format!("shortcuts.mouse.{key}"));
    }
    key.to_owned()
}

/// The "?" button of the toolbar, with the page's shortcuts below it.
pub fn shortcuts_help() -> Popover {
    Popover::new("debugger-shortcuts")
        .anchor(Anchor::TopRight)
        .offset(px(HELP_GAP))
        .trigger(
            Button::new("debugger-shortcuts-toggle")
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
                                .child(t(&format!("debugger.shortcuts.groups.{group}"))),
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
                                        .child(t(&format!("debugger.shortcuts.actions.{action}"))),
                                )
                                .child(
                                    div().flex().flex_shrink_0().gap(px(0.25 * REM)).children(
                                        keys.iter().map(|key| Kbd::label(key_label(key))),
                                    ),
                                )
                        }))
                }))
        })
}
