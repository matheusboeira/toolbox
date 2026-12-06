use std::{
    fs, io,
    path::{Path, PathBuf},
};

use gpui::{App, Global};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

const FILE_NAME: &str = "native-settings.json";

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

    /// A missing or unreadable file starts empty, as a cleared `localStorage` does.
    pub fn open(path: &Path) -> Self {
        let values = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Map<String, Value>>(&text).ok())
            .unwrap_or_default();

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

    pub fn set(&mut self, key: &str, value: &impl Serialize) -> io::Result<()> {
        self.values.insert(
            key.to_owned(),
            serde_json::to_value(value).map_err(io::Error::other)?,
        );
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(&self.values).map_err(io::Error::other)?;
        let written = self.path.with_extension("tmp");
        fs::write(&written, text)?;
        // Renamed over the old file, so a crash mid-write keeps the old values instead of an empty file.
        fs::rename(written, &self.path)
    }
}

pub trait AppStore {
    fn store(&self) -> &Store;
    fn store_mut(&mut self) -> &mut Store;
}

impl AppStore for App {
    fn store(&self) -> &Store {
        self.global::<Store>()
    }

    fn store_mut(&mut self) -> &mut Store {
        self.global_mut::<Store>()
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
    fn starts_empty_from_a_broken_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE_NAME);
        fs::write(&path, "{ not json").unwrap();

        assert_eq!(Store::open(&path).get::<String>("search.mode"), None);
    }
}
