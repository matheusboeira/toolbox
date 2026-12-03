use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::debugger::{self, Browser, DebugConnection, DebugEvent, InstallFolders, Profile};
use crate::edit_store;
use crate::open::{OpenerInfo, Openers};
use crate::preview::{self, Preview};
use crate::search::{self, ContentQuery, NameQuery, SearchEvent, SearchGeneration, SearchSummary};
use crate::source_file::{self, LineChange};

#[tauri::command]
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

#[tauri::command]
pub async fn search_names(
    query: NameQuery,
    on_event: Channel<SearchEvent>,
    generation: State<'_, Arc<SearchGeneration>>,
) -> Result<(), String> {
    let id = generation.start();
    let generation = Arc::clone(&generation);

    run_search(on_event, move |emit| {
        let keep_going = || generation.is_current(id);
        search::search_names(&query, emit, &keep_going)
    })
    .await
}

#[tauri::command]
pub async fn search_content(
    query: ContentQuery,
    on_event: Channel<SearchEvent>,
    generation: State<'_, Arc<SearchGeneration>>,
) -> Result<(), String> {
    let id = generation.start();
    let generation = Arc::clone(&generation);

    run_search(on_event, move |emit| {
        let keep_going = || generation.is_current(id);
        search::search_content(&query, emit, &keep_going)
    })
    .await
}

#[tauri::command]
pub async fn read_preview(path: String) -> Result<Preview, String> {
    let path = checked_path(&path)?;

    spawn_blocking(move || preview::read_preview(&path))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "read-failed".to_owned())
}

#[tauri::command]
pub async fn existing_paths(paths: Vec<String>) -> Result<Vec<String>, String> {
    spawn_blocking(move || {
        paths
            .into_iter()
            .filter(|path| Path::new(path).exists())
            .collect()
    })
    .await
    .map_err(|_| "unknown".to_owned())
}

#[tauri::command]
pub fn openers_for(path: String, openers: State<'_, Openers>) -> Vec<OpenerInfo> {
    openers.for_path(Path::new(&path))
}

#[tauri::command]
pub fn open_with(
    id: String,
    path: String,
    line: Option<u64>,
    openers: State<'_, Openers>,
) -> Result<(), String> {
    openers.open(&id, &checked_path(&path)?, line)
}

/// Returns once the browser accepted; the connection then lives on its own thread until it closes.
#[tauri::command]
pub async fn debugger_connect(
    browser: Browser,
    profile: Profile,
    on_event: Channel<DebugEvent>,
    connection: State<'_, DebugConnection>,
    app: AppHandle,
) -> Result<(), String> {
    let (port, path) = debugger::socket_address(&user_data(&app, browser, profile)?)?;
    let mut socket = spawn_blocking(move || debugger::connect(port, &path))
        .await
        .map_err(|_| "unknown".to_owned())??;
    let (outgoing, receiver) = std::sync::mpsc::channel();

    connection.replace(Some(outgoing));
    std::thread::spawn(move || {
        debugger::pump(&mut socket, &receiver, &|event| {
            let _ = on_event.send(event);
        });
    });
    Ok(())
}

/// `url` is opened when the browser starts; only a web address is passed on, never a command-line switch.
#[tauri::command]
pub async fn debugger_launch(
    browser: Browser,
    url: Option<String>,
    app: AppHandle,
) -> Result<(), String> {
    let url = url.filter(|url| url.starts_with("http://") || url.starts_with("https://"));
    let user_data = user_data(&app, browser, Profile::Dedicated)?;

    spawn_blocking(move || {
        debugger::launch(
            browser,
            &user_data,
            url.as_deref(),
            &InstallFolders::from_environment(),
        )
    })
    .await
    .map_err(|_| "unknown".to_owned())?
}

fn user_data(app: &AppHandle, browser: Browser, profile: Profile) -> Result<PathBuf, String> {
    match profile {
        Profile::Main => std::env::var_os("LOCALAPPDATA")
            .map(|folder| browser.main_user_data(Path::new(&folder)))
            .ok_or_else(|| "debugging-off".to_owned()),
        Profile::Dedicated => app
            .path()
            .app_local_data_dir()
            .map(|folder| browser.dedicated_user_data(&folder))
            .map_err(|_| "unknown".to_owned()),
    }
}

#[tauri::command]
pub fn debugger_send(text: String, connection: State<'_, DebugConnection>) -> Result<(), String> {
    connection.send(text)
}

#[tauri::command]
pub fn debugger_disconnect(connection: State<'_, DebugConnection>) {
    connection.replace(None);
}

/// Returns the path written, for the confirmation.
#[tauri::command]
pub async fn save_source_lines(
    root: String,
    relative: String,
    changes: Vec<LineChange>,
) -> Result<String, String> {
    let root = checked_path(&root)?;
    let path = spawn_blocking(move || source_file::save_lines(&root, &relative, &changes))
        .await
        .map_err(|_| "unknown".to_owned())??;

    // canonicalize() adds the verbatim prefix, which no one wants to read.
    Ok(path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned())
}

#[tauri::command]
pub async fn read_stored_edits(origin: String, app: AppHandle) -> Result<Option<String>, String> {
    let folder = edits_folder(&app)?;

    spawn_blocking(move || edit_store::read(&folder, &origin))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "read-failed".to_owned())
}

#[tauri::command]
pub async fn write_stored_edits(
    origin: String,
    text: Option<String>,
    app: AppHandle,
) -> Result<(), String> {
    let folder = edits_folder(&app)?;

    spawn_blocking(move || edit_store::write(&folder, &origin, text.as_deref()))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "write-failed".to_owned())
}

fn edits_folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|folder| folder.join("debugger-edits"))
        .map_err(|_| "unknown".to_owned())
}

fn checked_path(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);

    if !path.is_absolute() || !path.exists() {
        return Err("path-not-found".to_owned());
    }

    Ok(path)
}

async fn run_search(
    on_event: Channel<SearchEvent>,
    search: impl FnOnce(&(dyn Fn(SearchEvent) + Sync)) -> Result<SearchSummary, String> + Send + 'static,
) -> Result<(), String> {
    let finished = spawn_blocking(move || {
        let emit = |event: SearchEvent| {
            let _ = on_event.send(event);
        };
        let event = match search(&emit) {
            Ok(summary) => SearchEvent::Done(summary),
            Err(code) => SearchEvent::Failed { code },
        };

        emit(event);
    });

    finished.await.map_err(|_| "unknown".to_owned())
}
