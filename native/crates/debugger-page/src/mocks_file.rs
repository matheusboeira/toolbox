use std::path::PathBuf;

use gpui::{
    Anchor, AnyElement, AsyncWindowContext, ClickEvent, Context, IntoElement, ParentElement as _,
    PathPromptOptions, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::{
    Icon, Sizable as _, WindowExt as _,
    button::Button,
    notification::{Notification, NotificationType},
    popover::{Popover, PopoverState},
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, REM};

use crate::{
    mock_rules::{exported_rules, imported_rules},
    mocks::new_rule_id,
    page::DebuggerPage,
    target_menu::{MENU_GAP, disabled_menu_row, menu_row},
};

const RULES_FILE_NAME: &str = "toolbox-simulacoes.json";
const MENU_WIDTH: f32 = 11. * REM;

impl DebuggerPage {
    fn export_mocks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = exported_rules(&self.mocks.rules);
        let directory = std::env::home_dir().unwrap_or_default();
        let picked = cx.prompt_for_new_path(&directory, Some(RULES_FILE_NAME));
        cx.spawn_in(window, async move |page, cx| {
            let path = match picked.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                Ok(Err(error)) => return notify_exported(&page, Err(error.to_string()), cx),
                Err(error) => return notify_exported(&page, Err(error.to_string()), cx),
            };
            let written = cx
                .background_executor()
                .spawn(async move {
                    std::fs::write(&path, text)
                        .map(|()| path)
                        .map_err(|error| error.to_string())
                })
                .await;
            notify_exported(&page, written, cx);
        })
        .detach();
    }

    /// Imported rules go after the ones kept, so they never change which rule answers a call today.
    fn import_mocks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t("debugger.mocks.file.import").into()),
        });
        cx.spawn_in(window, async move |page, cx| {
            let path = match picked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) => return,
                Ok(Err(error)) => return notify_imported(&page, Err(error.to_string()), cx),
                Err(error) => return notify_imported(&page, Err(error.to_string()), cx),
            };
            let Some(path) = path else {
                return;
            };
            let text = cx
                .background_executor()
                .spawn(
                    async move { std::fs::read_to_string(path).map_err(|error| error.to_string()) },
                )
                .await;
            notify_imported(&page, text, cx);
        })
        .detach();
    }

    fn add_imported_mocks(&mut self, text: &str, cx: &mut Context<Self>) -> Result<usize, String> {
        let base = new_rule_id();
        let mut index = 0;
        let imported = imported_rules(text, || {
            index += 1;
            format!("{base}-{index}")
        })
        .map_err(|error| error.to_string())?;
        let count = imported.len();
        self.change_rules(|rules| rules.extend(imported), cx);
        Ok(count)
    }

    pub(crate) fn render_mocks_file_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_export = !self.mocks.rules.is_empty();
        let trigger = Button::new("mocks-file-menu")
            .outline()
            .small()
            .icon(Icon::new(IconName::Ellipsis))
            .tooltip(t("debugger.mocks.file.menu"));
        let page = cx.entity().downgrade();
        Popover::new("mocks-file-popover")
            .anchor(Anchor::TopRight)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let (id, icon, label) = (
                    "mocks-export",
                    Some(IconName::Download),
                    t("debugger.mocks.file.export"),
                );
                let export_page = page.clone();
                let export = if can_export {
                    menu_row(id, icon, label, &palette).on_click(cx.listener(
                        move |state, _: &ClickEvent, window, cx| {
                            state.dismiss(window, cx);
                            export_page
                                .update(cx, |page, cx| page.export_mocks(window, cx))
                                .ok();
                        },
                    ))
                } else {
                    disabled_menu_row(id, icon, label).text_color(palette.muted_foreground)
                };
                let import_page = page.clone();
                let import = menu_row(
                    "mocks-import",
                    Some(IconName::Upload),
                    t("debugger.mocks.file.import"),
                    &palette,
                )
                .on_click(cx.listener(move |state, _: &ClickEvent, window, cx| {
                    state.dismiss(window, cx);
                    import_page
                        .update(cx, |page, cx| page.import_mocks(window, cx))
                        .ok();
                }));
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(MENU_WIDTH))
                    .child(export)
                    .child(import)
                    .into_any_element()
            })
            .into_any_element()
    }
}

fn notify_exported(
    page: &WeakEntity<DebuggerPage>,
    written: Result<PathBuf, String>,
    cx: &mut AsyncWindowContext,
) {
    page.update_in(cx, |_, window, cx| {
        let note = match written {
            Ok(path) => Notification::success(path.display().to_string())
                .title(t("debugger.mocks.file.exported")),
            Err(message) => failure("debugger.mocks.file.exportFailed", message),
        };
        window.push_notification(note, cx);
    })
    .ok();
}

fn notify_imported(
    page: &WeakEntity<DebuggerPage>,
    text: Result<String, String>,
    cx: &mut AsyncWindowContext,
) {
    page.update_in(cx, |page, window, cx| {
        let note = match text.and_then(|text| page.add_imported_mocks(&text, cx)) {
            Ok(count) => Notification::success(t_with(
                "debugger.mocks.file.imported",
                &[("count", Param::Number(count as i64))],
            )),
            Err(message) => failure("debugger.mocks.file.importFailed", message),
        };
        window.push_notification(note, cx);
    })
    .ok();
}

fn failure(key: &str, message: String) -> Notification {
    Notification::new()
        .with_type(NotificationType::Error)
        .title(t(key))
        .message(message)
}
