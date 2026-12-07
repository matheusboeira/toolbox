use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::{App, Global};
use gpui_component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use toolbox_i18n::t;

const FILE_NAME: &str = "native-settings.json";
const BROKEN_FILE_NAME: &str = "native-settings.broken.json";

/// What the web UI keeps in `localStorage`: one JSON file of named values, read once and written on every change.
/// shortcut: nothing is carried over from the Tauri app's WebView storage, import it if the user asks.
pub struct Store {
    path: PathBuf,
    values: Map<String, Value>,
}

impl Global for Store {}

impl Store {
    /// The user's own app data folder, or the working folder when Windows names none.
    pub fn open_default() -> Self {
        let folder = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Toolbox");
        Self::open(&folder.join(FILE_NAME))
    }

    /// A missing file starts empty, as a cleared `localStorage` does. A damaged one is set aside first, so the next
    /// write does not wipe what the user could still mend by hand.
    pub fn open(path: &Path) -> Self {
        let values = match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                // Nowhere to tell a failure yet, before the window: the damaged file is then written over.
                let _ = fs::rename(path, path.with_file_name(BROKEN_FILE_NAME));
                Map::new()
            }),
            Err(_) => Map::new(),
        };

        Self {
            path: path.to_owned(),
            values,
        }
    }

    /// The folder the values live in, where other kept data goes beside them.
    pub fn folder(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new(""))
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.values
            .get(key)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
    }

    /// Only this key is written over the file as it is now, so another window of the app keeps the values it wrote.
    pub fn set(&mut self, key: &str, value: &impl Serialize) -> io::Result<()> {
        let value = serde_json::to_value(value).map_err(io::Error::other)?;
        self.values.insert(key.to_owned(), value.clone());
        let mut on_disk = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
            .unwrap_or_else(|| self.values.clone());
        on_disk.insert(key.to_owned(), value);
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(&on_disk).map_err(io::Error::other)?;
        let written = self.path.with_extension("tmp");
        fs::write(&written, text)?;
        // Renamed over the old file, so a crash mid-write keeps the old values instead of an empty file.
        fs::rename(written, &self.path)
    }
}

pub trait AppStore {
    fn store(&self) -> &Store;

    /// A write that fails is told in the app's window, even behind others; the value is kept for this run either way.
    fn save(&mut self, key: &str, value: &impl Serialize);
}

impl AppStore for App {
    fn store(&self) -> &Store {
        self.global::<Store>()
    }

    fn save(&mut self, key: &str, value: &impl Serialize) {
        let Err(error) = self.global_mut::<Store>().set(key, value) else {
            return;
        };
        let Some(window) = self
            .active_window()
            .or_else(|| self.windows().first().copied())
        else {
            return;
        };
        // Deferred: the window is busy handling the event that saved, and cannot take a notification until it ends.
        self.defer(move |cx| {
            window
                .update(cx, |_, window, cx| {
                    let failure = Notification::new()
                        .with_type(NotificationType::Error)
                        .title(t("app.saveFailed"))
                        .message(error.to_string());
                    window.push_notification(failure, cx);
                })
                .ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_values_across_openings() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("nested").join(FILE_NAME);
        Store::open(&path).set("search.mode", &"content").unwrap();

        assert_eq!(
            Store::open(&path).get::<String>("search.mode").as_deref(),
            Some("content")
        );
    }

    #[test]
    fn keeps_what_another_window_wrote() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        let (mut first, mut second) = (Store::open(&path), Store::open(&path));
        first.set("debugger.rules", &"kept").unwrap();
        second.set("search.mode", &"content").unwrap();

        let reopened = Store::open(&path);
        assert_eq!(
            reopened.get::<String>("debugger.rules").as_deref(),
            Some("kept")
        );
        assert_eq!(
            reopened.get::<String>("search.mode").as_deref(),
            Some("content")
        );
    }

    #[test]
    fn sets_a_broken_file_aside_and_starts_empty() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        fs::write(&path, "{ not json").unwrap();

        let mut store = Store::open(&path);
        assert_eq!(store.get::<String>("search.mode"), None);
        store.set("search.mode", &"content").unwrap();
        assert_eq!(
            fs::read_to_string(folder.path().join(BROKEN_FILE_NAME)).unwrap(),
            "{ not json"
        );
    }
}
