//! The plain Rust of the Tauri app, compiled here from its own files so both apps share one copy while both exist.
//! shortcut: the files stay under src-tauri, move them here when the Tauri app is removed.

#[path = "../../../../src-tauri/src/debugger.rs"]
pub mod debugger;
#[path = "../../../../src-tauri/src/edit_store.rs"]
pub mod edit_store;
pub mod editors;
#[path = "../../../../src-tauri/src/file_kind.rs"]
pub mod file_kind;
#[path = "../../../../src-tauri/src/open.rs"]
pub mod open;
#[path = "../../../../src-tauri/src/preview.rs"]
pub mod preview;
#[path = "../../../../src-tauri/src/search.rs"]
pub mod search;
pub mod update;

use std::path::PathBuf;

/// The folders searched until the user picks their own, as the Tauri app's `default_roots` command lists them.
pub fn default_roots() -> Vec<String> {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default();
    let candidates = [
        home.join("Projects"),
        home.join("Documents"),
        home.join("Downloads"),
        home.join("Desktop"),
        PathBuf::from(r"C:\Program Files"),
        PathBuf::from(r"C:\Program Files (x86)"),
    ];

    candidates
        .iter()
        .filter(|folder| folder.is_dir())
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect()
}
