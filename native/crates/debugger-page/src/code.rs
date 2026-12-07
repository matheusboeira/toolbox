use std::{ops::Range, sync::Arc};

use gpui::{
    AnyElement, AsyncApp, ClickEvent, Context, Div, FontWeight, HighlightStyle,
    InteractiveElement as _, InteractiveText, IntoElement, ListHorizontalSizingBehavior,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledText, WeakEntity, Window,
    combine_highlights, div, prelude::FluentBuilder as _, px, uniform_list,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem},
    scroll::{ScrollableElement as _, ScrollbarAxis},
};
use gpui_kit_assets::IconName;
use search_page::{
    expand_tabs, match_style,
    syntax::{LineColorer, LineColors, MAX_COLORED_LINES, SyntaxKind, syntax_for, tree_colors},
    text_selection::byte_at,
};
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{
    ActivePalette as _, MONO_FONT, Palette, REM, TEXT_SM, TEXT_XS, TINT_EMPHASIS, TINT_STRONG,
};

use crate::urls::file_name;
use crate::{
    breakpoints::Breakpoint,
    files::{PANEL_HEADER_HEIGHT, panel_card},
    line_edit::{LineEdit, edit_at, is_line_changed},
    open_files::FileTab,
    page::DebuggerPage,
    scripts::Source,
    urls::path_of,
};

/// Whole pixels: the code list and the editor round a fractional row height in opposite directions.
pub(crate) const LINE_HEIGHT: f32 = 20.;
pub(crate) const GUTTER_WIDTH: f32 = 4. * REM;
/// Between a line number and its code.
pub(crate) const GUTTER_END_PADDING: f32 = 0.75 * REM;
const DOT_SIZE: f32 = 0.5 * REM;
const RULE_DOT_RADIUS: f32 = 2.;
const PAUSED_BAR_WIDTH: f32 = 2.;
const EDITED_BAR_WIDTH: f32 = 3.;
const EDITED_BAR_INSET: f32 = 0.25 * REM;
const PATH_HEADER_HEIGHT: f32 = 2.25 * REM;
const TAB_MAX_WIDTH: f32 = 14. * REM;
const CLOSE_ICON_SIZE: f32 = 0.75 * REM;
/// Lines colored before the view shows them, so a long file shows its top colors at once.
const COLORED_PIECE_LINES: usize = 500;
pub(crate) const CODE_PADDING: f32 = 0.5 * REM;

/// How a gutter dot reads: a breakpoint on, one turned off, or none (shown on hover).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dot {
    On,
    Off,
    None,
}

fn syntax_path(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

impl DebuggerPage {
    pub(crate) fn render_code(&mut self, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let shown = self.shown_source().cloned();
        self.ensure_colors(cx);
        self.follow_reveal(shown.as_ref());
        let is_editor_shown = self.file_editor.as_ref().map(|editor| &editor.source_url)
            == shown.as_ref().map(|source| &source.url);
        if !is_editor_shown {
            self.file_editor = None;
        }
        let body = match &shown {
            Some(source) => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(self.render_path(source, &palette, cx))
                .child(match &self.file_editor {
                    Some(editor) => self
                        .render_file_editor(editor, &palette, cx)
                        .into_any_element(),
                    None => self.render_lines(source.lines.len(), cx),
                })
                .children(self.render_code_find_bar(cx)),
            None => div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(2.5 * REM))
                .text_size(px(TEXT_SM))
                .text_color(palette.muted_foreground)
                .child(div().w_full().text_center().child(t("debugger.pickSource"))),
        };

        panel_card(&palette)
            .flex_1()
            .min_w_0()
            .children(self.render_tab_bar(&palette, cx))
            .child(body)
    }

    /// The line clicked becomes the place's line: marked, and where the file editor and the external editor open.
    fn point_line(&mut self, line: u32, cx: &mut Context<Self>) {
        if let Some(place) = self.open_files.current.as_mut() {
            place.line = Some(line);
            cx.notify();
        }
    }

    pub(crate) fn pointed_line(&self) -> Option<u32> {
        self.open_files.current.as_ref()?.line
    }

    pub(crate) fn shown_source(&self) -> Option<&Source> {
        let place = self.open_files.current.as_ref()?;
        self.source_of(&place.url)
    }

    /// Each visit scrolls to its line, centered unless already in view; a visit with no line starts at the top.
    fn follow_reveal(&mut self, shown: Option<&Source>) {
        if self.shown_reveals == self.open_files.reveals || shown.is_none() {
            return;
        }
        self.shown_reveals = self.open_files.reveals;
        match self
            .open_files
            .current
            .as_ref()
            .and_then(|place| place.line)
        {
            Some(line) => self
                .code_scroll
                .scroll_to_item(line as usize, ScrollStrategy::Center),
            None => self
                .code_scroll
                .scroll_to_item_strict(0, ScrollStrategy::Top),
        }
    }

    /// Colors the shown file off the main thread, once per file.
    fn ensure_colors(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.shown_source() else {
            return;
        };
        let is_coloring = self
            .coloring
            .as_ref()
            .is_some_and(|(url, _)| url == &source.url);
        if self.colors.contains_key(&source.url) || is_coloring {
            return;
        }
        let url = source.url.clone();
        let lines = source.lines.clone();
        if let Some((unfinished, _)) = self.coloring.take() {
            self.colors.remove(&unfinished);
        }
        let colored_url = url.clone();
        let task = cx.spawn(async move |page, cx| {
            let path = syntax_path(&colored_url).to_owned();
            let whole = Arc::clone(&lines);
            let coloring = cx
                .background_executor()
                .spawn(async move { tree_colors(&path, &whole) });
            match coloring.await {
                Some(colors) => page
                    .update(cx, |page, cx| {
                        page.colored_piece(&colored_url, 0, colors, cx);
                        page.coloring = None;
                    })
                    .ok(),
                None => color_in_pieces(page, colored_url, lines, cx).await,
            };
        });
        self.coloring = Some((url, task));
    }

    /// Tells whether to go on: a file loaded again meanwhile dropped its colors, and is colored again from the top.
    fn colored_piece(
        &mut self,
        url: &str,
        start: usize,
        colors: Vec<LineColors>,
        cx: &mut Context<Self>,
    ) -> bool {
        cx.notify();
        let known = self.colors.entry(url.to_owned()).or_default();
        if known.len() != start {
            self.colors.remove(url);
            return false;
        }
        known.extend(colors);
        true
    }

    fn render_tab_bar(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let files = &self.open_files;
        if files.tabs.is_empty() && files.back.is_empty() && files.forward.is_empty() {
            return None;
        }
        let history = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.125 * REM))
            .px(px(0.25 * REM))
            .border_r_1()
            .border_color(palette.border)
            .child(
                Button::new("tab-back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .disabled(files.back.is_empty())
                    .tooltip(format!("{} (Alt+←)", t("debugger.tabs.back")))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.show(page.open_files.go_back(), cx)
                    })),
            )
            .child(
                Button::new("tab-forward")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowRight)
                    .disabled(files.forward.is_empty())
                    .tooltip(format!("{} (Alt+→)", t("debugger.tabs.forward")))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                        page.show(page.open_files.go_forward(), cx)
                    })),
            )
            .child(
                Button::new("tab-reveal")
                    .ghost()
                    .small()
                    .icon(IconName::LocateFixed)
                    .disabled(self.listed_current_url().is_none())
                    .tooltip(t("debugger.tabs.reveal"))
                    .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.reveal_in_files(cx))),
            );
        let tabs: Vec<AnyElement> = files
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.render_tab(index, tab, palette, cx))
            .collect();

        Some(
            div()
                .flex()
                .flex_shrink_0()
                .h(px(PANEL_HEADER_HEIGHT))
                .min_w_0()
                .border_b_1()
                .border_color(palette.border)
                .child(history)
                .child(
                    div()
                        .id("source-tabs")
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_x_scroll()
                        .children(tabs),
                ),
        )
    }

    fn render_tab(
        &self,
        index: usize,
        tab: &FileTab,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_current = self
            .open_files
            .current
            .as_ref()
            .is_some_and(|place| place.url == tab.url);
        let name = file_name(&tab.url);
        let close_label = t_with("debugger.tabs.close", &[("name", Param::Text(&name))]);
        let group: SharedString = format!("source-tab-{index}").into();
        let (picked, pinned, closed, middle_closed) = (
            tab.url.clone(),
            tab.url.clone(),
            tab.url.clone(),
            tab.url.clone(),
        );

        div()
            .id(("source-tab", index))
            .group(group.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.25 * REM))
            .max_w(px(TAB_MAX_WIDTH))
            .pl(px(0.75 * REM))
            .pr(px(0.25 * REM))
            .border_r_1()
            .border_color(palette.border)
            .text_size(px(TEXT_XS))
            .map(|tab| {
                if is_current {
                    tab.bg(palette.background).text_color(palette.foreground)
                } else {
                    tab.text_color(palette.muted_foreground)
                        .hover(|tab| tab.bg(palette.accent))
                }
            })
            .on_click(cx.listener(move |page, event: &ClickEvent, _, cx| {
                if event.click_count() > 1 {
                    page.show(page.open_files.pin(&pinned), cx);
                    return;
                }
                page.open_source(&picked, None, cx);
            }))
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |page, _, _, cx| {
                    page.show(page.open_files.close(&middle_closed), cx)
                }),
            )
            .child(
                div()
                    .truncate()
                    .when(!tab.is_pinned, |name| name.italic())
                    .child(name),
            )
            .child(
                div()
                    .id(("source-tab-close", index))
                    .flex_shrink_0()
                    .p(px(0.125 * REM))
                    .rounded(px(0.25 * REM))
                    .hover(|close| close.bg(palette.muted))
                    .when(!is_current, |close| {
                        close
                            .invisible()
                            .group_hover(group, |close| close.visible())
                    })
                    .tooltip(move |window, cx| {
                        gpui_component::tooltip::Tooltip::new(close_label.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        page.show(page.open_files.close(&closed), cx);
                    }))
                    .child(Icon::new(IconName::X).size(px(CLOSE_ICON_SIZE))),
            )
            .into_any_element()
    }

    /// Folders give way before the file name when the header is narrow; the full URL stays in the tooltip.
    fn render_path(&self, source: &Source, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let path = path_of(&source.url);
        let path = path.trim_start_matches('/');
        let cut = path.rfind('/').map_or(0, |at| at + 1);
        let (folder, name) = path.split_at(cut);

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(0.5 * REM))
            .min_h(px(PATH_HEADER_HEIGHT))
            .min_w_0()
            .pl(px(REM))
            .pr(px(0.5 * REM))
            .border_b_1()
            .border_color(palette.border)
            .text_size(px(TEXT_SM))
            .font_weight(FontWeight::MEDIUM)
            .child(
                div()
                    .truncate()
                    .text_color(palette.muted_foreground)
                    .child(folder.to_owned()),
            )
            .child(div().flex_shrink_0().child(name.to_owned()))
            .child(self.render_source_actions(source, palette, cx))
    }

    fn render_lines(&self, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let widest = self.shown_source().and_then(|source| {
            source
                .lines
                .iter()
                .enumerate()
                .max_by_key(|(_, line)| line.len())
                .map(|(index, _)| index)
        });
        let lines = uniform_list(
            "source-lines",
            count,
            cx.processor(|page, range: Range<usize>, _window, cx| {
                let palette = *cx.palette();
                range
                    .filter_map(|index| page.render_line(index, &palette, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.code_scroll)
        .with_width_from_item(widest)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .size_full()
        .py(px(CODE_PADDING))
        .font_family(MONO_FONT)
        .text_size(px(TEXT_XS));

        div()
            .id("code-lines")
            .relative()
            .flex_1()
            .min_h_0()
            .on_hover(cx.listener(|page, is_hovered: &bool, _, cx| {
                if !*is_hovered {
                    page.leave_hover(cx);
                }
            }))
            .child(lines)
            .scrollbar(&self.code_scroll, ScrollbarAxis::Both)
            .context_menu(self.line_menu(cx))
            .into_any_element()
    }

    /// The menu acts on the line right clicked, which the row records before the menu is built.
    fn line_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let page = cx.entity().downgrade();
        move |menu, _, cx| {
            let Some(entity) = page.upgrade() else {
                return menu;
            };
            let shown = entity.read(cx);
            let line = shown.menu_line;
            let is_restorable = shown.is_editing_on
                && shown.shown_source().is_some_and(|source| {
                    edit_at(&shown.line_edits.edits, &source.url, line)
                        .is_some_and(LineEdit::has_changes)
                });
            let page = page.clone();
            menu.item(
                PopupMenuItem::new(t("debugger.lineEdit.restore"))
                    .disabled(!is_restorable)
                    .on_click(move |_, window, cx| {
                        page.update(cx, |page, cx| page.restore_block(line, window, cx))
                            .ok();
                    }),
            )
        }
    }

    fn breakpoint_at(&self, url: &str, line: u32) -> Option<&Breakpoint> {
        self.breakpoints
            .iter()
            .find(|breakpoint| breakpoint.source_url == url && breakpoint.line == line)
    }

    fn render_line(
        &self,
        index: usize,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let source = self.shown_source()?;
        // shortcut: lines an edit adds show on its last row, joined by spaces, since the rows share one height; give
        // rows their own height if added lines need to read as lines. A space keeps the color ranges' byte offsets.
        let text = source.lines.get(index)?.replace('\n', " ");
        let line = index as u32;
        let breakpoint = self.breakpoint_at(&source.url, line);
        let dot = breakpoint.map_or(Dot::None, |breakpoint| {
            if breakpoint.is_on() {
                Dot::On
            } else {
                Dot::Off
            }
        });
        let has_rule = breakpoint.is_some_and(Breakpoint::has_rule);
        let is_paused = self.paused_line(&source.url) == Some(line);
        let is_marked = self.pointed_line() == Some(line);
        let label = t_with(
            if breakpoint.is_some() {
                "debugger.breakpoints.remove"
            } else {
                "debugger.breakpoints.add"
            },
            &[("line", Param::Number(i64::from(line) + 1))],
        );
        let url = source.url.clone();
        let group: SharedString = format!("gutter-{index}").into();
        let is_changed = is_line_changed(&self.line_edits.edits, &source.url, index);
        let colored = self.colored_text(&source.url, index, &text, palette);
        let layout = colored.layout().clone();
        let dragged = layout.clone();

        Some(
            div()
                .flex()
                .w_full()
                .h(px(LINE_HEIGHT))
                .line_height(px(LINE_HEIGHT))
                .pr(px(REM))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |page, _: &MouseDownEvent, _, cx| page.point_line(line, cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |page, _: &MouseDownEvent, _, _| page.menu_line = index),
                )
                .on_mouse_move(cx.listener(move |page, event: &MouseMoveEvent, _, cx| {
                    let to = (index, byte_at(&dragged, event.position));
                    page.extend_selection(to, event.pressed_button, cx)
                }))
                .when(is_marked, |row| row.bg(palette.selected))
                .when(is_paused, |row| {
                    row.relative()
                        .bg(palette.paused.opacity(TINT_STRONG))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(px(PAUSED_BAR_WIDTH))
                                .bg(palette.paused),
                        )
                })
                .child(
                    div()
                        .id(("gutter", index))
                        .relative()
                        .group(group.clone())
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_end()
                        .gap(px(0.375 * REM))
                        .w(px(GUTTER_WIDTH))
                        .pr(px(GUTTER_END_PADDING))
                        .text_color(palette.muted_foreground)
                        .tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(label.clone()).build(window, cx)
                        })
                        .on_click(cx.listener(move |page, event: &ClickEvent, window, cx| {
                            page.click_gutter(&url, line, event.modifiers().shift, window, cx)
                        }))
                        .when(is_changed, |gutter| {
                            gutter.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right(px(EDITED_BAR_INSET))
                                    .w(px(EDITED_BAR_WIDTH))
                                    .bg(palette.edited),
                            )
                        })
                        .child(gutter_dot(dot, has_rule, group, palette))
                        .child((index + 1).to_string()),
                )
                .child(
                    div()
                        .id(("code-hover", self.hover_generation))
                        .flex_1()
                        .whitespace_nowrap()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                                let at = (index, byte_at(&layout, event.position));
                                page.start_selection(at, event.click_count, window, cx)
                            }),
                        )
                        .child(self.hoverable_text(index, &text, colored, cx)),
                )
                .into_any_element(),
        )
    }

    /// While paused in this file, resting the pointer on a name shows its value.
    fn hoverable_text(
        &self,
        index: usize,
        text: &str,
        colored: StyledText,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.is_hover_source() {
            return colored.into_any_element();
        }
        let (expanded, _) = expand_tabs(text, &[]);
        let page = cx.entity().downgrade();
        InteractiveText::new(("code-text", index), colored)
            .on_hover(move |hovered, event, _, cx| {
                page.update(cx, |page, cx| {
                    page.hover_text(&expanded, hovered, event.position, cx)
                })
                .ok();
            })
            .into_any_element()
    }

    fn colored_text(&self, url: &str, index: usize, text: &str, palette: &Palette) -> StyledText {
        let colors = self
            .colors
            .get(url)
            .and_then(|colors| colors.get(index))
            .map_or(&[][..], Vec::as_slice);
        let (shown, highlights) = syntax_highlights(text, colors, palette);
        let found = self.found_on_line(index, text, palette);
        let selected = self.selection_on(url, index, shown.len()).map(|range| {
            let style = HighlightStyle {
                background_color: Some(palette.primary.opacity(TINT_EMPHASIS)),
                ..Default::default()
            };
            (range, style)
        });
        let marks = combine_highlights(found, selected);
        StyledText::new(shown).with_highlights(combine_highlights(highlights, marks))
    }

    /// Find's matches on the line, in the text with its tabs expanded.
    fn found_on_line(
        &self,
        index: usize,
        text: &str,
        palette: &Palette,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let Some(find) = self.code_find.as_ref() else {
            return Vec::new();
        };
        let (ranges, backgrounds): (Vec<_>, Vec<_>) =
            find.on_line(index, palette).into_iter().unzip();
        let (_, ranges) = expand_tabs(text, &ranges);
        ranges
            .into_iter()
            .zip(backgrounds)
            .map(|(range, background)| (range, match_style(background)))
            .collect()
    }

    pub(crate) fn paused_line(&self, url: &str) -> Option<u32> {
        let frame = self.selected_frame()?;
        (frame.source_url == url).then_some(frame.line)
    }

    /// Shift+click turns an existing breakpoint off or on instead of removing it, as in the browser's own tools.
    fn click_gutter(
        &mut self,
        url: &str,
        line: u32,
        is_shifted: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let switched = self
            .breakpoint_at(url, line)
            .filter(|_| is_shifted)
            .map(|breakpoint| (breakpoint.key(), !breakpoint.is_on()));
        match switched {
            Some((key, is_on)) => self.switch_breakpoint(&key, is_on, window, cx),
            None => self.toggle_breakpoint(url, line, window, cx),
        }
    }
}

/// A TextMate grammar is slow: the file is colored a piece at a time, so its top shows colors first.
async fn color_in_pieces(
    page: WeakEntity<DebuggerPage>,
    url: String,
    lines: Arc<[String]>,
    cx: &mut AsyncApp,
) -> Option<()> {
    let mut colorer = syntax_for(syntax_path(&url)).map(LineColorer::new);
    let end = lines.len().min(MAX_COLORED_LINES);
    let mut start = 0;
    loop {
        let piece_end = end.min(start + COLORED_PIECE_LINES);
        let piece = Arc::clone(&lines);
        let (back, colors) = cx
            .background_executor()
            .spawn(async move {
                let colors = colorer
                    .as_mut()
                    .map(|colorer| colorer.color(&piece[start..piece_end]))
                    .unwrap_or_default();
                (colorer, colors)
            })
            .await;
        colorer = back;
        // Fewer lines than asked: no grammar, or it failed on a line. The rest stays plain.
        let is_last = piece_end == end || colors.len() < piece_end - start;
        let is_kept = page.update(cx, |page, cx| page.colored_piece(&url, start, colors, cx));
        if is_last || !is_kept.unwrap_or_default() {
            return page.update(cx, |page, _| page.coloring = None).ok();
        }
        start = piece_end;
    }
}

fn gutter_dot(dot: Dot, has_rule: bool, group: SharedString, palette: &Palette) -> Div {
    let shape = div().flex_shrink_0().size(px(DOT_SIZE)).map(|shape| {
        if has_rule {
            shape.rounded(px(RULE_DOT_RADIUS))
        } else {
            shape.rounded_full()
        }
    });
    match dot {
        Dot::On => shape.bg(palette.destructive),
        Dot::Off => shape.border_1().border_color(palette.destructive),
        Dot::None => shape
            .bg(palette.destructive.opacity(TINT_EMPHASIS))
            .invisible()
            .group_hover(group, |dot| dot.visible()),
    }
}

/// A line with its syntax colors, tabs expanded.
pub(crate) fn syntax_text(
    text: &str,
    colors: &[(Range<usize>, SyntaxKind)],
    palette: &Palette,
) -> StyledText {
    let (text, highlights) = syntax_highlights(text, colors, palette);
    StyledText::new(text).with_highlights(highlights)
}

fn syntax_highlights(
    text: &str,
    colors: &[(Range<usize>, SyntaxKind)],
    palette: &Palette,
) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let ranges: Vec<Range<usize>> = colors.iter().map(|(range, _)| range.clone()).collect();
    let (text, ranges) = expand_tabs(text, &ranges);
    let highlights = ranges.into_iter().zip(colors).map(|(range, (_, kind))| {
        let style = HighlightStyle {
            color: Some(kind.color(&palette.syntax)),
            ..Default::default()
        };
        (range, style)
    });
    let highlights = highlights.collect();
    (text, highlights)
}
