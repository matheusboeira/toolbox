use std::path::{Path, PathBuf};

use gpui::{Context, Window};
use gpui_component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use search_page::open_file;
use toolbox_core::{open::Openers, preview::Preview};
use toolbox_i18n::t;

use crate::{page::DebuggerPage, project_folder::disk_path_of, scripts::Source};

impl DebuggerPage {
    /// The page's own copy wins over the one read from the project folder.
    pub(crate) fn source_of(&self, url: &str) -> Option<&Source> {
        self.sources.get(url).or_else(|| self.disk_sources.get(url))
    }

    /// A file the page has not loaded (a lazy route, a file of the project folder) is read from disk before it opens,
    /// and shown until the page loads its own copy. A file that is not text opens in its own app instead.
    /// shortcut: the read is a preview, so a file over its size limit opens cut short; read it whole if that bites.
    pub(crate) fn open_place(
        &mut self,
        url: &str,
        line: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let disk_path = self
            .project()
            .and_then(|project| disk_path_of(&project.folder, url));
        let Some(disk_path) = disk_path.filter(|_| self.source_of(url).is_none()) else {
            return self.open_source(url, line, cx);
        };
        let url = url.to_owned();
        let read = cx.background_executor().spawn(async move {
            let path = PathBuf::from(disk_path);
            let preview = toolbox_core::preview::read_preview(&path);
            (path, preview)
        });
        cx.spawn_in(window, async move |page, cx| {
            let (path, preview) = read.await;
            let failure = match preview {
                Ok(Preview::Text { lines, .. }) => {
                    page.update(cx, |page, cx| page.show_disk_source(url, lines, line, cx))
                        .ok();
                    return;
                }
                Ok(Preview::Binary) => cx
                    .background_executor()
                    .spawn(async move { open_in_its_app(&path) })
                    .await
                    .err()
                    .map(|message| ("search.goToFile.openFailed", message)),
                Err(error) => Some(("debugger.codeSearch.readFailed", error.to_string())),
            };
            if let Some((key, message)) = failure {
                page.update_in(cx, |_, window, cx| {
                    window.push_notification(read_failure(key, message), cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The file opens in the first app that handles its extension, as search's "Go to file" does.
    pub(crate) fn go_to_file(&self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let detect = cx.background_executor().spawn(async move {
            let openers = Openers::detect();
            let opener = openers.for_path(Path::new(&path)).into_iter().next();
            (openers, opener, path)
        });
        cx.spawn_in(window, async move |page, cx| {
            let (openers, Some(opener), path) = detect.await else {
                return;
            };
            page.update_in(cx, |_, window, cx| {
                open_file(&openers, &opener, &path, None, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn show_disk_source(
        &mut self,
        url: String,
        lines: Vec<String>,
        line: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let source = Source {
            url: url.clone(),
            script_id: String::new(),
            source_index: None,
            lines,
        };
        self.disk_sources.insert(url.clone(), source);
        self.open_source(&url, line, cx);
    }
}

fn open_in_its_app(path: &Path) -> Result<(), String> {
    let openers = Openers::detect();
    let opener = openers.for_path(path).into_iter().next();
    opener.map_or(Ok(()), |opener| openers.open(opener.id, path, None))
}

fn read_failure(key: &str, message: String) -> Notification {
    Notification::new()
        .with_type(NotificationType::Error)
        .title(t(key))
        .message(message)
}
