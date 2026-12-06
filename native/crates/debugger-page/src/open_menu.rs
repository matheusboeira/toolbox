use std::rc::Rc;

use gpui::{
    App, ClickEvent, Hsla, IntoElement, ParentElement as _, Styled as _, WeakEntity, Window, div,
    px,
};
use gpui_component::{
    Icon,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui_kit_assets::IconName;
use toolbox_core::open::OpenerInfo;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::REM;

use crate::{files::TEXT_XS, page::DebuggerPage};

/// What the "Abrir com" menu offers for the file in view.
pub(crate) struct OpenChoices {
    pub openers: Vec<OpenerInfo>,
    pub missing: Vec<OpenerInfo>,
    pub preferred: Option<String>,
    pub line: Option<u32>,
    pub path: String,
    pub note_color: Hsla,
}

/// The editors first, each with the line it opens at, then the other ways to open the file, with their icons.
pub(crate) fn open_with_menu(
    menu: PopupMenu,
    choices: &Rc<OpenChoices>,
    page: &WeakEntity<DebuggerPage>,
) -> PopupMenu {
    let (editors, others): (Vec<OpenerInfo>, Vec<OpenerInfo>) =
        choices.openers.iter().partition(|opener| opener.is_editor);
    let menu = editors
        .into_iter()
        .fold(menu.label(t("search.goToFile.openWith")), |menu, opener| {
            menu.item(editor_item(opener, choices, page))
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
                .on_click(open_on_click(opener, choices, page)),
        )
    })
}

fn editor_item(
    opener: OpenerInfo,
    choices: &Rc<OpenChoices>,
    page: &WeakEntity<DebuggerPage>,
) -> PopupMenuItem {
    let name = short_name(opener.label_key);
    let note = choices.line.filter(|_| opener.takes_line).map(|line| {
        t_with(
            "debugger.openWith.line",
            &[("line", Param::from(line as usize))],
        )
    });
    let note_color = choices.note_color;
    let row_name = name.clone();
    PopupMenuItem::element(move |_, _| row(row_name.clone(), note.clone(), note_color))
        .accessibility_label(name)
        .checked(choices.preferred.as_deref() == Some(opener.id))
        .on_click(open_on_click(opener, choices, page))
}

fn missing_item(label_key: &'static str, note_color: Hsla) -> PopupMenuItem {
    let note = t("debugger.openWith.notInstalled");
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
                .text_size(px(TEXT_XS))
                .text_color(note_color)
                .child(note)
        }))
}

fn open_on_click(
    opener: OpenerInfo,
    choices: &Rc<OpenChoices>,
    page: &WeakEntity<DebuggerPage>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (choices, page) = (choices.clone(), page.clone());
    move |_, window, cx| {
        page.update(cx, |page, cx| {
            page.open_with(&opener, &choices.path, window, cx);
        })
        .ok();
    }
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
