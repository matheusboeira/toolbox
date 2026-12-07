use std::{collections::HashSet, ops::Range, rc::Rc};

use gpui::{
    App, AppContext as _, ClickEvent, ClipboardItem, Context, Div, Entity, InteractiveElement as _,
    KeyDownEvent, ParentElement as _, Styled as _, Subscription, WeakEntity, Window, div, font,
    prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Disableable as _, Icon, Selectable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _, DropdownButton},
    input::{
        Editor, EditorState, GutterStyle, InputEvent, LineDecoration, LineDecorationCollection,
        LineDecorationProvider, Position,
    },
    kbd::Kbd,
    notification::{Notification, NotificationType},
};
use gpui_kit_assets::IconName;
use search_page::{OpenChoices, OpenHandler, open_with_menu, opener_label};
use toolbox_core::editors::{PREFERRED_EDITOR_KEY, missing_editors};
use toolbox_i18n::{Param, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, CONTROL_RADIUS, MONO_FONT, Palette, REM, TEXT_XS};

use crate::{
    code::{CODE_PADDING, GUTTER_END_PADDING, GUTTER_WIDTH, LINE_HEIGHT},
    line_edit::{LineRange, edited_line_count, range_text},
    page::DebuggerPage,
    project_folder::disk_path_of,
    scripts::Source,
};

const ICON_SIZE: f32 = 0.875 * REM;
const ACTIONS_GAP: f32 = 0.25 * REM;
/// The height of a small button, which the edit count's box matches.
const ACTION_HEIGHT: f32 = 1.5 * REM;
const EDIT_DOT_SIZE: f32 = 0.5 * REM;
const FLOATING_INSET: f32 = REM;
/// gpui-component pads a code editor's line numbers by its size's padding, but never by more than this.
const EDITOR_GUTTER_PADDING: f32 = 6.;
/// gpui-component leaves room for this many digits however short the file.
const EDITOR_MIN_DIGITS: usize = 3;
const EDITOR_LANGUAGES: [(&str, &str); 6] = [
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
];

/// The whole file, open in an editor over the code view until it is applied or cancelled.
pub(crate) struct FileEditor {
    pub source_url: String,
    pub state: Entity<EditorState>,
    /// Puts the line numbers where the code view has them: the editor sizes its gutter to their digits.
    ///
    /// shortcut: measured when the editor opens, so an edit that adds a digit to the line count shifts the numbers
    /// by one digit until it opens again.
    gutter_inset: f32,
    _current_line: LineDecorationCollection,
    _entries: Subscription,
}

/// The cursor's line takes the background the code view gives the line it points at.
struct CurrentLine(WeakEntity<EditorState>);

impl LineDecorationProvider for CurrentLine {
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let Some(state) = self.0.upgrade() else {
            return Vec::new();
        };
        let row = state.read(cx).cursor_position().line as usize;
        rows.contains(&row)
            .then(|| LineDecoration::new(row).with_background(cx.palette().selected))
            .into_iter()
            .collect()
    }
}

fn gutter_inset(line_count: usize, window: &Window) -> f32 {
    let text_system = window.text_system();
    let font_id = text_system.resolve_font(&font(MONO_FONT));
    let digit = f32::from(text_system.layout_width(font_id, px(TEXT_XS), '0'));
    let digits = line_count.max(1).to_string().len().max(EDITOR_MIN_DIGITS) as f32;
    (GUTTER_WIDTH - GUTTER_END_PADDING - EDITOR_GUTTER_PADDING - digits * digit).max(0.)
}

/// The editor's own name for the file's language, or the extension itself, which it takes for most.
fn editor_language(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    EDITOR_LANGUAGES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or(extension, |(_, language)| (*language).to_owned())
}

fn lock_label_key(is_read_only: bool, is_editing_on: bool, is_unlocked: bool) -> &'static str {
    if is_read_only {
        return "debugger.lineEdit.readOnly";
    }
    if !is_editing_on {
        return "debugger.lineEdit.editingOff";
    }
    if is_unlocked {
        "debugger.lineEdit.lock"
    } else {
        "debugger.lineEdit.unlock"
    }
}

/// Read-only files are those the page did not load, read from the project folder.
pub(crate) fn is_read_only(source: &Source) -> bool {
    source.script_id.is_empty()
}

/// The text each edit lays over its lines may hold more or fewer lines, so the editor's row of a source line counts
/// the edits above it as typed.
fn editor_row(source: &Source, page: &DebuggerPage, line: usize) -> u32 {
    if line == 0 {
        return 0;
    }
    let above = LineRange {
        first: 0,
        last: line.min(source.lines.len()) - 1,
    };
    range_text(&source.lines, &page.line_edits.edits, &source.url, above)
        .split('\n')
        .count() as u32
}

impl DebuggerPage {
    /// The source line at the top of the code view, with the part of it scrolled past, and how many lines it shows.
    fn code_view_lines(&self) -> (f32, usize) {
        let scroll = self.code_scroll.0.borrow();
        let scrolled = -f32::from(scroll.base_handle.offset().y) - CODE_PADDING;
        let height = f32::from(scroll.base_handle.bounds().size.height);
        (
            (scrolled / LINE_HEIGHT).max(0.),
            (height / LINE_HEIGHT) as usize,
        )
    }

    /// Opens scrolled as the code view was, its cursor on the last line clicked if that line is in view.
    pub(crate) fn open_file_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self
            .shown_source()
            .filter(|source| self.is_editing_on && !is_read_only(source))
            .cloned()
        else {
            return;
        };
        let whole = LineRange {
            first: 0,
            last: source.lines.len().saturating_sub(1),
        };
        let text = range_text(&source.lines, &self.line_edits.edits, &source.url, whole);
        let (top, shown_lines) = self.code_view_lines();
        let first_line = top as usize;
        let cursor_line = self
            .pointed_line()
            .map(|line| line as usize)
            .filter(|line| (first_line..first_line + shown_lines).contains(line))
            .unwrap_or(top.ceil() as usize);
        let row = editor_row(&source, self, cursor_line);
        let top_row = f64::from(editor_row(&source, self, first_line)) + f64::from(top.fract());
        let language = editor_language(&source.url);
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .soft_wrap(false)
                .folding(false)
                .searchable(true)
        });
        state.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.set_cursor_position(Position::new(row, 0), window, cx);
            state.set_scroll_y_f64(-top_row * f64::from(LINE_HEIGHT), cx);
        });
        let current_line = state.update(cx, |state, cx| {
            state.create_line_decorations_collection(
                Rc::new(CurrentLine(cx.entity().downgrade())),
                cx,
            )
        });
        let line_count = state.read(cx).value().lines().count();
        let entries = cx.subscribe_in(&state, window, |page, _, event: &InputEvent, window, cx| {
            if matches!(
                event,
                InputEvent::PressEnter {
                    secondary: true,
                    ..
                }
            ) {
                page.apply_file_editor(window, cx);
            }
        });
        self.file_editor = Some(FileEditor {
            source_url: source.url,
            state,
            gutter_inset: gutter_inset(line_count, window),
            _current_line: current_line,
            _entries: entries,
        });
        cx.notify();
    }

    fn apply_file_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.file_editor else {
            return;
        };
        let url = editor.source_url.clone();
        let text = editor.state.read(cx).value().to_string();
        self.submit_file_edit(&url, text, window, cx);
    }

    pub(crate) fn close_file_editor(&mut self, cx: &mut Context<Self>) {
        self.file_editor = None;
        cx.notify();
    }

    fn copy_file(&self, source: &Source, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(source.lines.join("\n")));
        let note = Notification::new()
            .with_type(NotificationType::Success)
            .message(t("debugger.lineEdit.copied"));
        window.push_notification(note, cx);
    }

    /// The header's edit count, undo, copy and lock act on the shown file.
    pub(crate) fn render_source_actions(
        &self,
        source: &Source,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let edit_count = edited_line_count(&self.line_edits.edits, &source.url);
        let copied = source.clone();
        div()
            .ml_auto()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(ACTIONS_GAP))
            .when_some((edit_count > 0).then_some(edit_count), |actions, count| {
                actions.child(self.render_edit_count(&source.url, count, palette, cx))
            })
            .child(self.render_go_to_file(&source.url, cx))
            .child(
                Button::new("copy-file")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Copy).size(px(ICON_SIZE)))
                    .tooltip(t("debugger.lineEdit.copyTitle"))
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.copy_file(&copied, window, cx)
                    })),
            )
            .child(self.render_edit_lock(source, cx))
    }

    /// Opens the file in the editor the user picked, its menu in any other way to open it, grouped as the stepping
    /// buttons are.
    fn render_go_to_file(&self, url: &str, cx: &mut Context<Self>) -> DropdownButton {
        let path = self
            .project()
            .and_then(|project| disk_path_of(&project.folder, url));
        let openers = path
            .as_deref()
            .map_or_else(Vec::new, |path| self.openers_for(path, cx));
        let missing = missing_editors(&openers);
        let preferred: Option<String> = cx.store().get(PREFERRED_EDITOR_KEY);
        let default = openers.first().copied();
        let tooltip = match (&path, default) {
            (None, _) => t("debugger.lineEdit.goToFileNoProject"),
            (Some(_), Some(opener)) => opener_label(opener.label_key),
            (Some(_), None) => t("search.goToFile.button"),
        };
        let choices = OpenChoices {
            openers,
            missing,
            preferred,
            line: self.pointed_line().map(|line| u64::from(line) + 1),
            note_color: cx.palette().muted_foreground,
        };
        let (page, menu_path) = (cx.entity().downgrade(), path.clone().unwrap_or_default());
        let on_open: OpenHandler = Rc::new(move |opener, window, cx| {
            page.update(cx, |page, cx| {
                page.open_with(opener, &menu_path, window, cx)
            })
            .ok();
        });
        let main_path = path.clone();
        let main = Button::new("open-in-editor")
            .icon(Icon::new(IconName::SquareArrowOutUpRight).size(px(ICON_SIZE)))
            .tooltip(tooltip)
            .disabled(default.is_none())
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                if let (Some(opener), Some(path)) = (default, &main_path) {
                    page.open_with(&opener, path, window, cx);
                }
            }));
        DropdownButton::new("go-to-file")
            .outline()
            .small()
            .disabled(path.is_none())
            .menu_accessibility_label(t("search.goToFile.more"))
            .button(main)
            .dropdown_menu(move |menu, _, _| open_with_menu(menu, &choices, &on_open))
    }

    fn render_edit_count(
        &self,
        url: &str,
        count: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let url = url.to_owned();
        let count_label = t_with("debugger.lineEdit.count", &[("count", Param::from(count))]);
        div()
            .flex()
            .items_center()
            .gap(px(ACTIONS_GAP))
            .h(px(ACTION_HEIGHT))
            .pl(px(0.5 * REM))
            .pr(px(0.125 * REM))
            .rounded(px(CONTROL_RADIUS))
            .border_1()
            .border_color(palette.border)
            .child(
                div()
                    .size(px(EDIT_DOT_SIZE))
                    .rounded(px(2.))
                    .bg(palette.edited),
            )
            .child(count_label)
            .child(
                Button::new("restore-file")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::RotateCcw).size(px(ICON_SIZE)))
                    .label(t("debugger.lineEdit.undo"))
                    .tooltip(t("debugger.lineEdit.restoreAll"))
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.restore_files(&HashSet::from([url.clone()]), window, cx)
                    })),
            )
    }

    /// Locking again leaves the editor without applying, as Escape does.
    fn render_edit_lock(&self, source: &Source, cx: &mut Context<Self>) -> Button {
        let is_unlocked = self
            .file_editor
            .as_ref()
            .is_some_and(|editor| editor.source_url == source.url);
        let label = t(lock_label_key(
            is_read_only(source),
            self.is_editing_on,
            is_unlocked,
        ));
        let icon = if is_unlocked {
            IconName::LockOpen
        } else {
            IconName::Lock
        };
        Button::new("edit-lock")
            .ghost()
            .small()
            .icon(Icon::new(icon).size(px(ICON_SIZE)))
            .selected(is_unlocked)
            .disabled(is_read_only(source) || !self.is_editing_on)
            .tooltip(label)
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                if is_unlocked {
                    page.close_file_editor(cx);
                } else {
                    page.open_file_editor(window, cx);
                }
            }))
    }

    pub(crate) fn render_file_editor(
        &self,
        editor: &FileEditor,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let actions = div()
            .absolute()
            .right(px(FLOATING_INSET))
            .bottom(px(FLOATING_INSET))
            .flex()
            .gap(px(ACTIONS_GAP))
            .p(px(ACTIONS_GAP))
            .rounded(px(CONTROL_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.popover)
            .shadow_md()
            .child(
                Button::new("apply-file-edit")
                    .primary()
                    .xsmall()
                    .icon(Icon::new(IconName::Check).size(px(ICON_SIZE)))
                    .label(t("debugger.lineEdit.apply"))
                    .child(Kbd::label("Ctrl+Enter"))
                    .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                        page.apply_file_editor(window, cx)
                    })),
            )
            .child(
                Button::new("cancel-file-edit")
                    .ghost()
                    .xsmall()
                    .label(t("debugger.lineEdit.cancel"))
                    .child(Kbd::label("Esc"))
                    .on_click(
                        cx.listener(|page, _: &ClickEvent, _, cx| page.close_file_editor(cx)),
                    ),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .on_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    page.close_file_editor(cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .pl(px(editor.gutter_inset))
                    .child(
                        Editor::new(&editor.state)
                            .flex_1()
                            .appearance(false)
                            .font_family(MONO_FONT)
                            .text_size(px(TEXT_XS))
                            .line_height(px(LINE_HEIGHT))
                            .gutter_style(GutterStyle::default().with_gap(px(GUTTER_END_PADDING))),
                    ),
            )
            .child(actions)
    }
}

#[cfg(test)]
mod tests {
    use gpui_component::highlighter::{HighlightTheme, SyntaxHighlighter};

    use super::*;

    #[test]
    fn names_the_editor_language_by_the_file_extension() {
        assert_eq!(editor_language("http://h/src/App.tsx?t=1"), "tsx");
        assert_eq!(editor_language("http://h/src/main.MJS"), "javascript");
        assert_eq!(editor_language("http://h/src/README"), "");
    }

    fn colored_parts<'a>(language: &str, code: &'a str) -> Vec<&'a str> {
        let rope = gpui_component::Rope::from_str(code);
        let mut highlighter = SyntaxHighlighter::new(language);
        highlighter.update(None, &rope, None);
        let theme = HighlightTheme::default_dark();
        highlighter
            .styles(&(0..code.len()), &*theme)
            .into_iter()
            .filter(|(_, style)| style.color.is_some())
            .map(|(range, _)| &code[range])
            .collect()
    }

    #[test]
    fn colors_tsx_keywords_strings_and_tags() {
        search_page::syntax::register_tsx_highlights();
        let colored = colored_parts("tsx", "const name = <App title='toolbox' />;");

        assert!(colored.contains(&"const"), "{colored:?}");
        assert!(colored.contains(&"'toolbox'"), "{colored:?}");
        assert!(colored.contains(&"App"), "{colored:?}");
    }
}
