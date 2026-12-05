use std::{
    mem,
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui::{AsyncApp, Context, Task, WeakEntity};
use serde::{Deserialize, Serialize};
use toolbox_core::{
    file_kind::FileKind,
    search::{
        self, ContentQuery, FoundFile, NameQuery, SearchEvent, SearchGeneration, SearchSummary,
    },
};

/// How often found files reach the list while a search runs, as the web UI flushes them.
const FLUSH_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchMode {
    All,
    Apps,
    Documents,
    #[default]
    Content,
}

impl SearchMode {
    pub const ALL: [Self; 4] = [Self::All, Self::Apps, Self::Documents, Self::Content];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Apps => "apps",
            Self::Documents => "documents",
            Self::Content => "content",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentOptions {
    pub is_case_sensitive: bool,
    pub is_whole_word: bool,
    pub is_regex: bool,
}

pub struct SearchRequest {
    pub text: String,
    pub mode: SearchMode,
    pub roots: Vec<String>,
    pub filter: String,
    pub options: ContentOptions,
}

#[derive(Default)]
pub struct SearchState {
    pub files: Vec<FoundFile>,
    pub summary: Option<SearchSummary>,
    pub error: Option<String>,
    pub is_searching: bool,
}

/// What the walker threads hand to the window: files found since the last flush, and the end once it comes.
#[derive(Default)]
struct Inbox {
    found: Vec<FoundFile>,
    end: Option<Result<SearchSummary, String>>,
}

/// Something that shows a search: the run writes its state and asks it to redraw.
pub trait ShowsSearch: 'static {
    fn search_state(&mut self) -> &mut SearchState;

    /// Called once a search ends with its summary, not when it fails or is replaced.
    fn search_finished(&mut self, cx: &mut Context<Self>)
    where
        Self: Sized;
}

/// Starting a search bumps the generation, so the walkers of the one before quit on their next file. Dropping the
/// returned task stops the flushing.
pub fn start<T: ShowsSearch>(
    request: SearchRequest,
    generation: &Arc<SearchGeneration>,
    cx: &mut Context<T>,
) -> Task<()> {
    let id = generation.start();
    let generation = Arc::clone(generation);
    let inbox = Arc::new(Mutex::new(Inbox::default()));
    let walker_inbox = Arc::clone(&inbox);
    cx.background_executor()
        .spawn(async move {
            let emit = |event: SearchEvent| receive(&walker_inbox, event);
            let keep_going = || generation.is_current(id);
            let end = run(&request, &emit, &keep_going);
            walker_inbox.lock().expect("the inbox lock").end = Some(end);
        })
        .detach();

    cx.spawn(async move |page: WeakEntity<T>, cx: &mut AsyncApp| {
        flush_until_done(page, inbox, cx).await
    })
}

fn run(
    request: &SearchRequest,
    emit: &(dyn Fn(SearchEvent) + Sync),
    keep_going: &(dyn Fn() -> bool + Sync),
) -> Result<SearchSummary, String> {
    let kind = match request.mode {
        SearchMode::Content => {
            let query = ContentQuery {
                pattern: request.text.clone(),
                roots: request.roots.clone(),
                filter: request.filter.clone(),
                is_case_sensitive: request.options.is_case_sensitive,
                is_whole_word: request.options.is_whole_word,
                is_regex: request.options.is_regex,
            };
            return search::search_content(&query, emit, keep_going);
        }
        SearchMode::All => FileKind::All,
        SearchMode::Apps => FileKind::Apps,
        SearchMode::Documents => FileKind::Documents,
    };
    let query = NameQuery {
        text: request.text.clone(),
        roots: request.roots.clone(),
        kind,
        filter: request.filter.clone(),
    };

    search::search_names(&query, emit, keep_going)
}

fn receive(inbox: &Mutex<Inbox>, event: SearchEvent) {
    let mut inbox = inbox.lock().expect("the inbox lock");
    match event {
        SearchEvent::Found(file) => inbox.found.push(file),
        SearchEvent::Done(summary) => inbox.end = Some(Ok(summary)),
        SearchEvent::Failed { code } => inbox.end = Some(Err(code)),
    }
}

async fn flush_until_done<T: ShowsSearch>(
    page: WeakEntity<T>,
    inbox: Arc<Mutex<Inbox>>,
    cx: &mut AsyncApp,
) {
    loop {
        cx.background_executor().timer(FLUSH_INTERVAL).await;
        let (found, end) = {
            let mut inbox = inbox.lock().expect("the inbox lock");
            (mem::take(&mut inbox.found), inbox.end.take())
        };
        let is_done = end.is_some();
        let is_finished = matches!(end, Some(Ok(_)));
        let is_shown = page.update(cx, |page, cx| {
            let state = page.search_state();
            state.files.extend(found);
            match end {
                Some(Ok(summary)) => state.summary = Some(summary),
                Some(Err(code)) => state.error = Some(code),
                None => {}
            }
            state.is_searching = !is_done;
            if is_finished {
                page.search_finished(cx);
            }
            cx.notify();
        });
        if is_done || is_shown.is_err() {
            return;
        }
    }
}
