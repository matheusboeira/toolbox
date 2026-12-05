use gpui::{
    Anchor, AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use gpui_component::{
    Icon, WindowExt as _,
    button::Button,
    notification::{Notification, NotificationType},
    popover::{Popover, PopoverState},
};
use gpui_kit_assets::IconName;
use toolbox_i18n::t;
use toolbox_storage::AppStore as _;
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::{
    page::DebuggerPage,
    project_folder::{PROJECT_FOLDERS_KEY, ProjectFolder, folder_name},
    target_menu::{MENU_GAP, menu_row},
    urls::origin_of,
};

const BUTTON_MAX_WIDTH: f32 = 12. * REM;
const MENU_MIN_WIDTH: f32 = 12. * REM;
const MENU_MAX_WIDTH: f32 = 24. * REM;
const TEXT_XS: f32 = 0.75 * REM;

impl DebuggerPage {
    pub(crate) fn tab_origin(&self) -> Option<String> {
        let tab = self
            .tabs
            .iter()
            .find(|tab| Some(&tab.target_id) == self.tab_id.as_ref())?;
        origin_of(&tab.url).map(str::to_owned)
    }

    /// The folder belongs to the page's origin, like the stored edits.
    pub(crate) fn project(&self) -> Option<&ProjectFolder> {
        let origin = self.tab_origin()?;
        self.project_folders
            .iter()
            .find(|known| known.origin == origin)
    }

    fn change_project_folders(
        &mut self,
        change: impl FnOnce(&mut Vec<ProjectFolder>),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.project_folders);
        self.disk_sources.clear();
        let _ = cx
            .store_mut()
            .set(PROJECT_FOLDERS_KEY, &self.project_folders);
        cx.notify();
    }

    /// Picking a folder means the user wants to save in it, so it starts editable.
    fn choose_project_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(origin) = self.tab_origin() else {
            return;
        };
        let is_editable = self.project().is_none_or(|known| known.is_editable);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t("debugger.project.pick").into()),
        });
        cx.spawn_in(window, async move |page, cx| {
            let picked = match picked.await {
                Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
                Ok(Err(error)) => Err(error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            page.update_in(cx, |page, window, cx| match picked {
                Ok(Some(folder)) => {
                    let chosen = ProjectFolder {
                        origin,
                        folder: folder.display().to_string(),
                        is_editable,
                    };
                    page.change_project_folders(
                        |folders| {
                            folders.retain(|known| known.origin != chosen.origin);
                            folders.push(chosen);
                        },
                        cx,
                    );
                }
                Ok(None) => {}
                Err(message) => window.push_notification(
                    Notification::new()
                        .with_type(NotificationType::Error)
                        .title(t("debugger.project.pickFailed"))
                        .message(message),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    fn forget_project_folder(&mut self, cx: &mut Context<Self>) {
        let Some(origin) = self.tab_origin() else {
            return;
        };
        self.change_project_folders(|folders| folders.retain(|known| known.origin != origin), cx);
    }

    pub(crate) fn render_project_folder_menu(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(project) = self.project() else {
            return Button::new("project-folder")
                .outline()
                .icon(Icon::new(IconName::FolderCode))
                .label(t("debugger.project.label"))
                .tooltip(t("debugger.project.pickTitle"))
                .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                    page.choose_project_folder(window, cx)
                }))
                .into_any_element();
        };
        let folder = project.folder.clone();
        let trigger = Button::new("project-folder")
            .outline()
            .max_w(px(BUTTON_MAX_WIDTH))
            .icon(Icon::new(IconName::FolderCode))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(folder_name(&folder).to_owned()),
            )
            .tooltip(folder.clone());
        let muted = palette.muted_foreground;
        let page = cx.entity().downgrade();
        Popover::new("project-folder-popover")
            .anchor(Anchor::TopLeft)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let change_page = page.clone();
                let forget_page = page.clone();
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(MENU_MIN_WIDTH))
                    .max_w(px(MENU_MAX_WIDTH))
                    .child(
                        div()
                            .id("project-folder-path")
                            .px(px(0.5 * REM))
                            .py(px(0.375 * REM))
                            .text_size(px(TEXT_XS))
                            .text_color(muted)
                            .truncate()
                            .tooltip({
                                let folder = folder.clone();
                                move |window, cx| {
                                    gpui_component::tooltip::Tooltip::new(folder.clone())
                                        .build(window, cx)
                                }
                            })
                            .child(folder.clone()),
                    )
                    .child(
                        menu_row(
                            "project-folder-change",
                            Some(IconName::FolderOpen),
                            t("debugger.project.changeAction"),
                            &palette,
                        )
                        .on_click(cx.listener(
                            move |state, _: &ClickEvent, window, cx| {
                                state.dismiss(window, cx);
                                change_page
                                    .update(cx, |page, cx| page.choose_project_folder(window, cx))
                                    .ok();
                            },
                        )),
                    )
                    .child(
                        menu_row(
                            "project-folder-forget",
                            Some(IconName::FolderX),
                            t("debugger.project.forget"),
                            &palette,
                        )
                        .on_click(cx.listener(
                            move |state, _: &ClickEvent, window, cx| {
                                state.dismiss(window, cx);
                                forget_page
                                    .update(cx, |page, cx| page.forget_project_folder(cx))
                                    .ok();
                            },
                        )),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}
