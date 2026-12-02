mod commands;
mod file_kind;
mod open;
mod preview;
mod search;

use std::sync::Arc;

use open::Openers;
use search::SearchGeneration;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(SearchGeneration::default()))
        .manage(Openers::detect())
        .invoke_handler(tauri::generate_handler![
            commands::default_roots,
            commands::search_names,
            commands::search_content,
            commands::read_preview,
            commands::existing_paths,
            commands::openers_for,
            commands::open_with,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Toolbox window");
}
