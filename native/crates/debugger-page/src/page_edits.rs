use std::{collections::HashSet, path::PathBuf};

use gpui::{
    Anchor, AnyElement, App, ClickEvent, Context, IntoElement as _, ParentElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::{
    Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::Button,
    notification::{Notification, NotificationType},
    popover::{Popover, PopoverState},
    switch::Switch,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, REM};

use crate::protocol::failure;
use crate::{
    files::FilesPanel,
    line_edit::{LineEdit, with_edited_lines},
    line_edits::{FileEdit, edited_files},
    page::DebuggerPage,
    stored_edits::{KeptEdits, RestoredEdits, read_kept, stored_edits, write_kept},
    target_menu::MENU_GAP,
};

pub const EDITING_KEY: &str = "toolbox.debugger.isEditingOn";
const EDITS_FOLDER: &str = "debugger-edits";
const POPOVER_WIDTH: f32 = 20. * REM;
const DOT_SIZE: f32 = 0.5 * REM;

fn edits_folder(cx: &App) -> PathBuf {
    cx.store().folder().join(EDITS_FOLDER)
}

pub(crate) fn stored_is_editing_on(cx: &App) -> bool {
    cx.store().get::<String>(EDITING_KEY).as_deref() != Some("false")
}

impl DebuggerPage {
    /// Kept per page origin, so the next session serves them again; one write at a time, so a slow first write of a
    /// large script never races the next edit's.
    pub(crate) fn keep_edits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let edits = &self.line_edits;
        let Some(origin) = edits.origin.clone() else {
            return;
        };
        let stored = stored_edits(
            &edits.edits,
            &edits.built_scripts,
            &edits.built_lines,
            &origin,
        );
        let builts = stored
            .iter()
            .flat_map(|stored| &stored.scripts)
            .filter_map(|script| {
                Some((
                    script.part.clone(),
                    edits.built_scripts.get(&script.url)?.clone(),
                ))
            })
            .collect();
        let kept = KeptEdits {
            origin,
            stored: stored
                .map(|stored| serde_json::to_string(&stored).expect("stored edits serialize")),
            builts,
        };
        let (folder, written) = (edits_folder(cx), edits.written_parts.clone());
        let previous = self.line_edits.storing.take();
        let storing = cx.spawn_in(window, async move |page, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let write = cx
                .background_executor()
                .spawn(async move { write_kept(&folder, &kept, &written) });
            if let Err(error) = write.await {
                page.update_in(cx, |_, window, cx| {
                    window.push_notification(
                        failure(t("debugger.storedEdits.keepFailed"), error.to_string()),
                        cx,
                    )
                })
                .ok();
            }
        });
        self.line_edits.storing = Some(storing);
    }

    /// The page running now loaded before the edits were served, so they run from its next load.
    pub(crate) fn restore_stored_edits(
        &mut self,
        origin: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.line_edits.origin = origin.clone();
        let Some(origin) = origin.filter(|_| self.is_editing_on) else {
            return;
        };
        let folder = edits_folder(cx);
        cx.spawn_in(window, async move |page, cx| {
            let read_origin = origin.clone();
            let read = cx
                .background_executor()
                .spawn(async move { read_kept(&folder, &read_origin) })
                .await;
            page.update_in(cx, |page, window, cx| {
                let is_current = page.is_editing_on
                    && page.line_edits.origin.as_deref() == Some(origin.as_str());
                match read {
                    Ok(Some(restored)) if is_current => page.serve_restored(restored, cx),
                    Ok(_) => {}
                    Err(error) => window.push_notification(
                        failure(t("debugger.storedEdits.readFailed"), error.to_string()),
                        cx,
                    ),
                }
            })
            .ok();
        })
        .detach();
    }

    /// A file edited while the kept edits were read keeps its new edits: the kept ones of that file are left out.
    fn serve_restored(&mut self, restored: RestoredEdits, cx: &mut Context<Self>) {
        let line_edits = &mut self.line_edits;
        let edited: HashSet<String> = line_edits
            .edits
            .iter()
            .map(|edit| edit.script_url.clone())
            .collect();
        let mut script_urls = Vec::new();
        if let Ok(mut written) = line_edits.written_parts.lock() {
            for (url, part, built) in restored.builts {
                if edited.contains(&url) {
                    continue;
                }
                written.insert(part, built.clone());
                line_edits.built_scripts.insert(url.clone(), built);
                script_urls.push(url);
            }
        }
        for (url, lines) in restored.stored.source_lines {
            line_edits.built_lines.entry(url).or_insert(lines);
        }
        let shown: Vec<LineEdit> = restored
            .stored
            .edits
            .into_iter()
            .filter(|edit| !edited.contains(&edit.script_url))
            .collect();
        let next = [shown.clone(), line_edits.edits.clone()].concat();
        self.apply_edit(FileEdit { next, shown }, &script_urls, cx);
        cx.notify();
    }

    /// Off, the page runs its own files and nothing can be edited; the kept edits wait for the switch to come back on.
    pub(crate) fn change_editing_on(
        &mut self,
        is_on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = cx.store_mut().set(EDITING_KEY, &is_on.to_string());
        self.is_editing_on = is_on;
        self.line_edits.is_reload_pending = true;
        let (kind, key) = if is_on {
            self.restore_stored_edits(self.line_edits.origin.clone(), window, cx);
            (NotificationType::Success, "debugger.storedEdits.turnedOn")
        } else {
            self.drop_served_edits();
            (NotificationType::Warning, "debugger.storedEdits.turnedOff")
        };
        window.push_notification(Notification::new().with_type(kind).message(t(key)), cx);
        cx.notify();
    }

    fn drop_served_edits(&mut self) {
        let typed: Vec<LineEdit> = self
            .line_edits
            .edits
            .iter()
            .map(LineEdit::typed_back)
            .collect();
        let urls: HashSet<&str> = typed.iter().map(|edit| edit.source_url.as_str()).collect();
        for url in urls {
            self.colors.remove(url);
        }
        self.line_edits.edits.clear();
        self.line_edits.built_scripts.clear();
        self.line_edits.built_lines.clear();
        self.line_edits.overrides.clear();
        self.line_edits.serving.clear();
        self.file_editor = None;
        self.apply_fetch_patterns();
        with_edited_lines(&mut self.sources, &typed);
        self.code_search.mark_stale();
    }

    /// Edits are kept per page origin and only run after a reload, so the switch acts on the page, not on a file.
    pub(crate) fn render_page_edits(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = *cx.palette();
        let is_on = self.is_editing_on;
        let trigger = Button::new("page-edits")
            .outline()
            .icon(Icon::new(if is_on {
                IconName::Pencil
            } else {
                IconName::PencilOff
            }))
            .label(t("debugger.storedEdits.label"))
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(DOT_SIZE))
                    .rounded_full()
                    .bg(if is_on {
                        palette.running
                    } else {
                        palette.destructive
                    }),
            );
        let edited_count = edited_files(&self.line_edits.edits).len();
        let page = cx.entity().downgrade();
        Popover::new("page-edits-popover")
            .anchor(Anchor::TopLeft)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let switch_page = page.clone();
                let show_page = page.clone();
                let files = t_with(
                    "debugger.storedEdits.files",
                    &[("count", Param::from(edited_count))],
                );
                div()
                    .flex()
                    .flex_col()
                    .gap(px(0.5 * REM))
                    .w(px(POPOVER_WIDTH))
                    .p(px(0.25 * REM))
                    .text_sm()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(0.75 * REM))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(t("debugger.storedEdits.use"))
                            .child(Switch::new("page-edits-switch").checked(is_on).on_click(
                                move |is_on, window, cx| {
                                    switch_page
                                        .update(cx, |page, cx| {
                                            page.change_editing_on(*is_on, window, cx)
                                        })
                                        .ok();
                                },
                            )),
                    )
                    .child(
                        div()
                            .text_color(palette.muted_foreground)
                            .child(t(if is_on {
                                "debugger.storedEdits.on"
                            } else {
                                "debugger.storedEdits.off"
                            })),
                    )
                    .child(div().h(px(1.)).bg(palette.border))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(0.75 * REM))
                            .child(div().text_color(palette.muted_foreground).child(files))
                            .child(
                                Button::new("show-edited")
                                    .outline()
                                    .small()
                                    .icon(Icon::new(IconName::FileDiff))
                                    .label(t("debugger.storedEdits.show"))
                                    .disabled(edited_count == 0)
                                    .on_click(cx.listener(
                                        move |state, _: &ClickEvent, window, cx| {
                                            state.dismiss(window, cx);
                                            show_page
                                                .update(cx, |page, cx| {
                                                    page.show_files_panel(FilesPanel::Edited, cx)
                                                })
                                                .ok();
                                        },
                                    )),
                            ),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}
