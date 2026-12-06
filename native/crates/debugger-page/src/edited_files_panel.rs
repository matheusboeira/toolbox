use std::collections::HashSet;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
    transparent_black,
};
use gpui_component::{
    Icon, Sizable as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, Palette, REM, TINT_LIGHT, TINT_STRONG};

use crate::{
    line_edits::{EditedFile, edited_files},
    page::DebuggerPage,
    urls::path_of,
};

const ICON_SIZE: f32 = 0.875 * REM;
const DOT_SIZE: f32 = 0.5 * REM;
const ROW_RADIUS: f32 = 0.375 * REM;

/// What an undo in the panel waits to confirm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RestoreTarget {
    File(String),
    All,
}

impl DebuggerPage {
    pub(crate) fn render_edited_files(&self, content: Div, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        let files = edited_files(&self.line_edits.edits);
        if files.is_empty() {
            return content.child(
                div()
                    .px(px(0.25 * REM))
                    .text_color(palette.muted_foreground)
                    .child(t("debugger.edited.empty")),
            );
        }
        let summary = t_with(
            "debugger.edited.summary",
            &[("count", Param::from(files.len()))],
        );
        content
            .child(
                div()
                    .id("edited-files")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(1.))
                    .overflow_y_scroll()
                    .children(
                        files
                            .iter()
                            .map(|file| self.render_edited_row(file, &palette, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(0.5 * REM))
                    .pt(px(0.5 * REM))
                    .border_t_1()
                    .border_color(palette.border)
                    .text_color(palette.muted_foreground)
                    .child(div().min_w_0().truncate().child(summary))
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .flex_shrink_0()
                            .children(self.render_restore(RestoreTarget::All, &palette, cx)),
                    ),
            )
    }

    fn render_edited_row(
        &self,
        file: &EditedFile,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = path_of(&file.url).trim_start_matches('/').to_owned();
        let cut = path.rfind('/').map_or(0, |slash| slash + 1);
        let (folder, name) = path.split_at(cut);
        let title: SharedString = path.clone().into();
        let (url, line) = (file.url.clone(), file.first_line as u32);
        let lines = t_with(
            "debugger.edited.lines",
            &[("count", Param::from(file.line_count))],
        );
        let hover = palette.accent;
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .pr(px(0.125 * REM))
            .rounded(px(ROW_RADIUS))
            .hover(move |row| row.bg(hover))
            .child(
                div()
                    .id(SharedString::from(format!("edited-{}", file.url)))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(0.5 * REM))
                    .py(px(0.25 * REM))
                    .pl(px(0.5 * REM))
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.open_source(&url, Some(line), cx)
                    }))
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(DOT_SIZE))
                            .rounded(px(DOT_SIZE / 4.))
                            .bg(palette.edited),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_baseline()
                            .gap(px(0.375 * REM))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name.to_owned()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(palette.muted_foreground)
                                    .child(folder.to_owned()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(palette.muted_foreground)
                            .child(lines),
                    ),
            )
            .children(self.render_restore(RestoreTarget::File(file.url.clone()), palette, cx))
    }

    /// Undoing cannot be taken back, so it asks once more in place: check undoes, X keeps the edits.
    fn render_restore(
        &self,
        target: RestoreTarget,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let id = match &target {
            RestoreTarget::File(url) => url.clone(),
            RestoreTarget::All => String::from("all"),
        };
        let label_key = match target {
            RestoreTarget::File(_) => "debugger.edited.restore",
            RestoreTarget::All => "debugger.edited.restoreAll",
        };
        if self.restore_confirm.as_ref() != Some(&target) {
            let ask = Button::new(SharedString::from(format!("restore-{id}")))
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::Undo2).size(px(ICON_SIZE)))
                .tooltip(t(label_key))
                .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                    page.restore_confirm = Some(target.clone());
                    cx.notify();
                }));
            return vec![ask.into_any_element()];
        }
        let destructive = palette.destructive;
        let destructive_ghost = ButtonCustomVariant::new(cx)
            .color(transparent_black())
            .foreground(destructive)
            .hover_foreground(destructive)
            .hover(destructive.opacity(TINT_LIGHT))
            .active(destructive.opacity(TINT_STRONG));
        let confirm = Button::new(SharedString::from(format!("confirm-restore-{id}")))
            .custom(destructive_ghost)
            .xsmall()
            .icon(Icon::new(IconName::Check).size(px(ICON_SIZE)))
            .tooltip(t("debugger.edited.confirm"))
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                let urls = page.restore_urls(&target);
                page.restore_confirm = None;
                page.restore_files(&urls, window, cx);
            }));
        let cancel = Button::new(SharedString::from(format!("cancel-restore-{id}")))
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::X).size(px(ICON_SIZE)))
            .tooltip(t("debugger.edited.cancel"))
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                page.restore_confirm = None;
                cx.notify();
            }));
        vec![confirm.into_any_element(), cancel.into_any_element()]
    }

    fn restore_urls(&self, target: &RestoreTarget) -> HashSet<String> {
        match target {
            RestoreTarget::File(url) => HashSet::from([url.clone()]),
            RestoreTarget::All => self
                .line_edits
                .edits
                .iter()
                .map(|edit| edit.source_url.clone())
                .collect(),
        }
    }
}
