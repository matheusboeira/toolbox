use std::rc::Rc;

use gpui::{App, Hsla, IntoElement, ParentElement as _, Styled as _, Window, div, px};
use gpui_component::{
    Icon,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit_assets::IconName;
use toolbox_core::open::OpenerInfo;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::REM;

const NOTE_TEXT_SIZE: f32 = 0.75 * REM;

/// What the "Abrir com" menu offers for a file.
pub struct OpenChoices {
    pub openers: Vec<OpenerInfo>,
    pub missing: Vec<OpenerInfo>,
    pub preferred: Option<String>,
    pub line: Option<u64>,
    pub note_color: Hsla,
}

pub type OpenHandler = Rc<dyn Fn(&OpenerInfo, &mut Window, &mut App)>;

/// The editors first, each with the line it opens at, then the other ways to open the file, with their icons.
pub fn open_with_menu(menu: PopupMenu, choices: &OpenChoices, on_open: &OpenHandler) -> PopupMenu {
    let (editors, others): (Vec<OpenerInfo>, Vec<OpenerInfo>) =
        choices.openers.iter().partition(|opener| opener.is_editor);
    let menu = editors
        .into_iter()
        .fold(menu.label(t("search.goToFile.openWith")), |menu, opener| {
            menu.item(editor_item(opener, choices, on_open))
        });
    let menu = choices.missing.iter().fold(menu, |menu, opener| {
        menu.item(missing_item(opener.label_key, choices.note_color))
    });
    let menu = if others.is_empty() {
        menu
    } else {
        menu.separator()
    };
    others.into_iter().fold(menu, |menu, opener| {
        menu.item(
            PopupMenuItem::new(short_name(opener.label_key))
                .icon(Icon::new(other_icon(opener.label_key)))
                .on_click(open_on_click(opener, on_open)),
        )
    })
}

fn editor_item(opener: OpenerInfo, choices: &OpenChoices, on_open: &OpenHandler) -> PopupMenuItem {
    let name = short_name(opener.label_key);
    let note = choices.line.filter(|_| opener.takes_line).map(|line| {
        t_with(
            "search.goToFile.line",
            &[(
                "line",
                Param::from(usize::try_from(line).unwrap_or(usize::MAX)),
            )],
        )
    });
    let note_color = choices.note_color;
    let row_name = name.clone();
    PopupMenuItem::element(move |_, _| row(row_name.clone(), note.clone(), note_color))
        .accessibility_label(name)
        .checked(choices.preferred.as_deref() == Some(opener.id))
        .on_click(open_on_click(opener, on_open))
}

fn missing_item(label_key: &'static str, note_color: Hsla) -> PopupMenuItem {
    let note = t("search.goToFile.notInstalled");
    PopupMenuItem::element(move |_, _| row(short_name(label_key), Some(note.clone()), note_color))
        .accessibility_label(short_name(label_key))
        .disabled(true)
}

fn row(name: String, note: Option<String>, note_color: Hsla) -> impl IntoElement {
    div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(2. * REM))
        .child(name)
        .children(note.map(|note| {
            div()
                .text_size(px(NOTE_TEXT_SIZE))
                .text_color(note_color)
                .child(note)
        }))
}

fn open_on_click(
    opener: OpenerInfo,
    on_open: &OpenHandler,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on_open = on_open.clone();
    move |_, window, cx| on_open(&opener, window, cx)
}

fn short_name(label_key: &str) -> String {
    t(&format!("openerNames.{label_key}"))
}

fn other_icon(label_key: &str) -> IconName {
    match label_key {
        "terminal" => IconName::SquareTerminal,
        "reveal" => IconName::FolderOpen,
        "run" | "run-as-administrator" => IconName::Play,
        _ => IconName::AppWindow,
    }
}
