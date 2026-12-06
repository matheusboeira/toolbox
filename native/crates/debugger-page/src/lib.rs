mod breakpoint_groups;
mod breakpoint_list;
mod breakpoints;
mod code;
mod code_search;
mod connect;
mod console;
mod console_entries;
mod copy_formats;
mod disk_files;
mod disk_hits;
mod edit_value;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
mod file_hunks;
mod file_rows;
mod files;
mod har;
mod hover_expression;
mod inspect;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
mod line_edit;
mod mock_editor;
mod mock_rules;
mod mock_script;
mod mock_script_editor;
mod mocks;
mod mocks_file;
mod mocks_order;
mod mocks_panel;
mod network;
mod network_actions;
mod network_body_search;
mod network_detail;
mod network_export;
mod network_requests;
mod open_files;
mod page;
mod project_folder;
mod project_folder_menu;
mod protocol;
mod quick_open;
mod quick_open_dialog;
mod scripts;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
mod served_script;
mod session;
mod shortcuts;
mod side_tabs;
mod sidebar;
mod source_map;
mod source_search;
mod stepping;
mod target_menu;
mod toolbar;
mod urls;
mod value_hover;
mod variables;

pub use page::DebuggerPage;
