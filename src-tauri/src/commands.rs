use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::async_runtime::spawn_blocking;
use tauri::ipc::{Channel, InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, State};

use crate::debugger::{self, Browser, DebugConnection, DebugEvent, Profile};
use crate::edit_store;
use crate::open::{OpenerInfo, Openers};
use crate::ports::{self, PortsSnapshot};
use crate::preview::{self, Preview};
use crate::search::{self, ContentQuery, NameQuery, SearchEvent, SearchGeneration, SearchSummary};
use crate::source_file::{self, LineChange};
use crate::text_file;

/// The header naming the part `write_stored_part` writes; the UI sends the same name.
const PART_HEADER: &str = "x-stored-part";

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

/// Returns once the browser accepted; the connection then lives on its own thread until it closes. `url` is
/// opened when the app starts the browser; only a web address is passed on, never a command-line switch.
#[tauri::command]
pub async fn debugger_connect(
    browser: Browser,
    profile: Profile,
    url: Option<String>,
    on_event: Channel<DebugEvent>,
    connection: State<'_, DebugConnection>,
    app: AppHandle,
) -> Result<(), String> {
    let url = url.filter(|url| url.starts_with("http://") || url.starts_with("https://"));
    let user_data = user_data(&app, browser, profile)?;
    let link =
        spawn_blocking(move || debugger::open_link(browser, profile, &user_data, url.as_deref()))
            .await
            .map_err(|_| "unknown".to_owned())??;
    let (outgoing, receiver) = std::sync::mpsc::channel();

    connection.replace(Some(outgoing));
    std::thread::spawn(move || {
        link.pump(receiver, &|event| {
            let _ = on_event.send(event);
        });
    });
    Ok(())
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

#[tauri::command]
pub async fn read_stored_part(name: String, app: AppHandle) -> Result<Response, String> {
    let folder = edits_folder(&app)?;

    spawn_blocking(move || edit_store::read_part(&folder, &name))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map(Response::new)
        .map_err(|_| "read-failed".to_owned())
}

/// The bytes come as the raw request body, not JSON: a large bundle's script and map are hundreds of megabytes.
#[tauri::command]
pub async fn write_stored_part(request: Request<'_>, app: AppHandle) -> Result<(), String> {
    let folder = edits_folder(&app)?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("unknown".to_owned());
    };
    let name = request
        .headers()
        .get(PART_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "unknown".to_owned())?
        .to_owned();
    let bytes = bytes.clone();

    spawn_blocking(move || edit_store::write_part(&folder, &name, &bytes))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "write-failed".to_owned())
}

#[tauri::command]
pub async fn remove_stored_part(name: String, app: AppHandle) -> Result<(), String> {
    let folder = edits_folder(&app)?;

    spawn_blocking(move || edit_store::remove_part(&folder, &name))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "write-failed".to_owned())
}

#[tauri::command]
pub async fn read_text_file(path: String) -> Result<String, String> {
    let path = checked_path(&path)?;

    spawn_blocking(move || text_file::read(&path))
        .await
        .map_err(|_| "unknown".to_owned())?
        .map_err(|_| "read-failed".to_owned())
}

/// The path comes from the save dialog, so the file may not exist yet, but its folder must.
#[tauri::command]
pub async fn write_text_file(path: String, text: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() || !path.parent().is_some_and(Path::exists) {
        return Err("path-not-found".to_owned());
    }

    spawn_blocking(move || text_file::write(&path, &text))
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

#[tauri::command]
pub async fn list_ports() -> Result<PortsSnapshot, String> {
    spawn_blocking(ports::snapshot)
        .await
        .map_err(|_| "unknown".to_owned())?
}

#[tauri::command]
pub async fn end_process(pid: u32) -> Result<(), String> {
    spawn_blocking(move || ports::end_process(pid))
        .await
        .map_err(|_| "unknown".to_owned())?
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
