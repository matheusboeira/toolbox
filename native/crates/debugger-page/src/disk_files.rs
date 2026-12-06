use std::path::{Path, PathBuf};

use gpui::{App, Context, Window};
use gpui_component::WindowExt as _;
use search_page::open_file;
use toolbox_core::{
    editors::{PREFERRED_EDITOR_KEY, preferring},
    open::{OpenerInfo, Openers},
    preview::Preview,
};
use toolbox_i18n::t;
use toolbox_storage::AppStore as _;

use crate::protocol::failure;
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
            let problem = match preview {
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
            if let Some((key, message)) = problem {
                page.update_in(cx, |_, window, cx| {
                    window.push_notification(failure(t(key), message), cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The ways to open a file on disk, the editor the user picked first, here or in search.
    pub(crate) fn openers_for(&self, path: &str, cx: &App) -> Vec<OpenerInfo> {
        let editor: Option<String> = cx.store().get(PREFERRED_EDITOR_KEY);
        self.openers.as_ref().map_or_else(Vec::new, |openers| {
            preferring(openers.for_path(Path::new(path)), editor.as_deref())
        })
    }

    /// Opens at the line the user pointed at. Picking an editor makes it the one files open in first, here and in
    /// search.
    pub(crate) fn open_with(
        &self,
        opener: &OpenerInfo,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(openers) = self.openers.clone() else {
            return;
        };
        if opener.is_editor {
            let _ = cx.store_mut().set(PREFERRED_EDITOR_KEY, &opener.id);
            cx.notify();
        }
        let line = self.pointed_line().map(|line| u64::from(line) + 1);
        open_file(&openers, opener, path, line, window, cx);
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
            lines: lines.into(),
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
