mod commands;
mod debugger;
mod edit_store;
mod file_kind;
mod open;
mod ports;
mod preview;
mod search;
mod source_file;
mod text_file;

use std::sync::Arc;

use debugger::DebugConnection;
use open::Openers;
use search::SearchGeneration;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(SearchGeneration::default()))
        .manage(Openers::detect())
        .manage(DebugConnection::default())
        .invoke_handler(tauri::generate_handler![
            commands::default_roots,
            commands::search_names,
            commands::search_content,
            commands::read_preview,
            commands::existing_paths,
            commands::openers_for,
            commands::open_with,
            commands::debugger_connect,
            commands::debugger_send,
            commands::debugger_disconnect,
            commands::save_source_lines,
            commands::read_stored_edits,
            commands::write_stored_edits,
            commands::read_stored_part,
            commands::write_stored_part,
            commands::remove_stored_part,
            commands::read_text_file,
            commands::write_text_file,
            commands::list_ports,
            commands::end_process,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Toolbox window");
}
