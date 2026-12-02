use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::State;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Channel;

use crate::open::{OpenerInfo, Openers};
use crate::preview::{self, Preview};
use crate::search::{self, ContentQuery, NameQuery, SearchEvent, SearchGeneration, SearchSummary};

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
        Ok(search::search_names(&query, emit, &keep_going))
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
