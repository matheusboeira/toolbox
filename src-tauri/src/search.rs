use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Instant, UNIX_EPOCH};

use grep_matcher::{LineTerminator, Matcher};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::sinks::Lossy;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};
use ignore::overrides::OverrideBuilder;
use ignore::{DirEntry, WalkBuilder, WalkState};
use serde::{Deserialize, Serialize};

use crate::file_kind::FileKind;

const MAX_NAME_RESULTS: usize = 150;

const MAX_CONTENT_FILES: usize = 150;

const MAX_HITS_PER_FILE: usize = 50;

const MAX_CONTENT_FILE_BYTES: u64 = 4 * 1024 * 1024;

const MAX_LINE_BYTES: usize = 400;

#[derive(Default)]
pub struct SearchGeneration(AtomicU64);

impl SearchGeneration {
    pub fn start(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.0.load(Ordering::SeqCst) == generation
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NameQuery {
    pub text: String,
    pub roots: Vec<String>,
    pub kind: FileKind,
    pub filter: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentQuery {
    pub pattern: String,
    pub roots: Vec<String>,
    pub filter: String,
    pub is_case_sensitive: bool,
    pub is_whole_word: bool,
    pub is_regex: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineHit {
    pub line: u64,
    pub text: String,
    /// UTF-16 offsets, the unit JavaScript strings index by, not byte offsets.
    pub ranges: Vec<[u32; 2]>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_ms: u64,
    pub hits: Vec<LineHit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum SearchEvent {
    Found(FoundFile),
    Done(SearchSummary),
    Failed { code: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSummary {
    pub files: usize,
    pub hits: usize,
    pub elapsed_ms: u64,
    pub is_truncated: bool,
    pub is_cancelled: bool,
}

struct Progress<'a> {
    files: AtomicUsize,
    hits: AtomicUsize,
    is_truncated: AtomicBool,
    max_files: usize,
    keep_going: &'a (dyn Fn() -> bool + Sync),
}

impl Progress<'_> {
    fn state(&self) -> WalkState {
        if self.is_truncated.load(Ordering::Relaxed) || !(self.keep_going)() {
            return WalkState::Quit;
        }

        WalkState::Continue
    }

    fn admit(&self, hits: usize) -> bool {
        if self.files.fetch_add(1, Ordering::Relaxed) >= self.max_files {
            self.is_truncated.store(true, Ordering::Relaxed);
            return false;
        }

        self.hits.fetch_add(hits, Ordering::Relaxed);
        true
    }

    fn summary(&self, started: Instant) -> SearchSummary {
        SearchSummary {
            files: self.files.load(Ordering::Relaxed).min(self.max_files),
            hits: self.hits.load(Ordering::Relaxed),
            elapsed_ms: started.elapsed().as_millis() as u64,
            is_truncated: self.is_truncated.load(Ordering::Relaxed),
            is_cancelled: !(self.keep_going)(),
        }
    }
}

/// shortcut: walks the roots again on every search (~0.5 s over Program Files); keep an index fed by the NTFS change
/// journal once roots grow past a few hundred thousand files.
pub fn search_names(
    query: &NameQuery,
    emit: &(dyn Fn(SearchEvent) + Sync),
    keep_going: &(dyn Fn() -> bool + Sync),
) -> Result<SearchSummary, String> {
    let started = Instant::now();
    let builder = walker(&query.roots, &query.filter)?;
    let is_only_files = has_included_glob(&query.filter);
    let wanted = query.text.trim().to_lowercase();
    let progress = Progress {
        files: AtomicUsize::new(0),
        hits: AtomicUsize::new(0),
        is_truncated: AtomicBool::new(false),
        max_files: MAX_NAME_RESULTS,
        keep_going,
    };

    if wanted.is_empty() {
        return Ok(progress.summary(started));
    }

    walk(builder, |entry| {
        let state = progress.state();
        let is_match = entry
            .file_name()
            .to_string_lossy()
            .to_lowercase()
            .contains(&wanted);

        if state == WalkState::Continue
            && is_match
            && query.kind.includes(entry.path())
            && (!is_only_files
                || entry
                    .file_type()
                    .is_some_and(|file_type| file_type.is_file()))
            && progress.admit(0)
        {
            emit(SearchEvent::Found(found_file(&entry, Vec::new())));
        }

        state
    });

    Ok(progress.summary(started))
}

pub fn search_content(
    query: &ContentQuery,
    emit: &(dyn Fn(SearchEvent) + Sync),
    keep_going: &(dyn Fn() -> bool + Sync),
) -> Result<SearchSummary, String> {
    let started = Instant::now();
    let matcher = content_matcher(query)?;
    let builder = walker(&query.roots, &query.filter)?;
    let progress = Progress {
        files: AtomicUsize::new(0),
        hits: AtomicUsize::new(0),
        is_truncated: AtomicBool::new(false),
        max_files: MAX_CONTENT_FILES,
        keep_going,
    };

    if query.pattern.is_empty() {
        return Ok(progress.summary(started));
    }

    walk_with_searcher(builder, |searcher, entry| {
        let state = progress.state();

        if state != WalkState::Continue || !is_searchable(&entry) {
            return state;
        }

        let hits = search_file(searcher, &matcher, entry.path());

        if !hits.is_empty() && progress.admit(hits.len()) {
            emit(SearchEvent::Found(found_file(&entry, hits)));
        }

        state
    });

    Ok(progress.summary(started))
}

fn content_matcher(query: &ContentQuery) -> Result<RegexMatcher, String> {
    RegexMatcherBuilder::new()
        .case_insensitive(!query.is_case_sensitive)
        .word(query.is_whole_word)
        .fixed_strings(!query.is_regex)
        .line_terminator(Some(b'\n'))
        .crlf(true)
        .build(&query.pattern)
        .map_err(|_| "invalid-pattern".to_owned())
}

fn is_searchable(entry: &DirEntry) -> bool {
    let is_file = entry
        .file_type()
        .is_some_and(|file_type| file_type.is_file());
    let size = entry
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or(u64::MAX);

    is_file && size <= MAX_CONTENT_FILE_BYTES
}

fn search_file(searcher: &mut Searcher, matcher: &RegexMatcher, path: &Path) -> Vec<LineHit> {
    let mut hits = Vec::new();
    let sink = Lossy(|line_number, line| {
        hits.push(line_hit(matcher, line_number, line));
        Ok(hits.len() < MAX_HITS_PER_FILE)
    });

    if searcher.search_path(matcher, path, sink).is_err() {
        return Vec::new();
    }

    hits
}

fn line_hit(matcher: &RegexMatcher, line_number: u64, line: &str) -> LineHit {
    let text = cut_at_char_boundary(line.trim_end_matches(['\r', '\n']), MAX_LINE_BYTES);
    let mut ranges = Vec::new();

    let _ = matcher.find_iter(text.as_bytes(), |found| {
        ranges.push([
            utf16_offset(text, found.start()),
            utf16_offset(text, found.end()),
        ]);
        true
    });

    LineHit {
        line: line_number,
        text: text.to_owned(),
        ranges,
    }
}

fn cut_at_char_boundary(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }

    let mut end = max_bytes;

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    &text[..end]
}

fn utf16_offset(text: &str, byte: usize) -> u32 {
    text[..byte].encode_utf16().count() as u32
}

fn found_file(entry: &DirEntry, hits: Vec<LineHit>) -> FoundFile {
    let metadata = entry.metadata().ok();
    let modified = metadata
        .as_ref()
        .and_then(|metadata| metadata.modified().ok());

    FoundFile {
        path: entry.path().to_string_lossy().into_owned(),
        name: entry.file_name().to_string_lossy().into_owned(),
        size: metadata.map(|metadata| metadata.len()).unwrap_or(0),
        modified_ms: modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0),
        hits,
    }
}

/// A root inside another is walked by that one already: walking both would list its files twice.
fn outermost_roots(roots: &[String]) -> Vec<&String> {
    let normalized = |root: &str| root.trim_end_matches(['\\', '/']).to_lowercase();
    let is_inside = |root: &str, other: &str| {
        let (root, other) = (normalized(root), normalized(other));
        root.starts_with(&format!("{other}\\")) || root.starts_with(&format!("{other}/"))
    };
    let mut kept: Vec<&String> = Vec::new();
    for root in roots {
        let is_known = kept
            .iter()
            .any(|known| normalized(known) == normalized(root));
        if !is_known && !roots.iter().any(|other| is_inside(root, other)) {
            kept.push(root);
        }
    }
    kept
}

fn walker(roots: &[String], filter: &str) -> Result<Option<WalkBuilder>, String> {
    let roots = outermost_roots(roots);
    let Some((first, rest)) = roots.split_first() else {
        return Ok(None);
    };
    let mut builder = WalkBuilder::new(first);

    for root in rest {
        builder.add(root);
    }

    // Without it, `.gitignore` is ignored outside a git repository and `node_modules` gets searched.
    builder.require_git(false);
    builder.overrides(file_filter(first, filter)?);
    Ok(Some(builder))
}

/// Globs separated by commas, `!` in front to exclude; an empty filter lets every file through.
/// shortcut: a glob with a `/` is relative to the first root only, build one walker per root if that matters.
fn file_filter(root: &str, filter: &str) -> Result<ignore::overrides::Override, String> {
    let mut builder = OverrideBuilder::new(root);

    // An `OverrideBuilder` glob is case-sensitive by default, but Windows file names are not.
    builder
        .case_insensitive(true)
        .map_err(|_| "invalid-filter".to_owned())?;

    for glob in filter
        .split(',')
        .map(str::trim)
        .filter(|glob| !glob.is_empty())
    {
        builder.add(glob).map_err(|_| "invalid-filter".to_owned())?;
        // A glob naming a folder (`src/components`) takes the files inside it too.
        if !glob.starts_with('!') {
            builder
                .add(&format!("{}/**", glob.trim_end_matches('/')))
                .map_err(|_| "invalid-filter".to_owned())?;
        }
    }

    builder.build().map_err(|_| "invalid-filter".to_owned())
}

/// The walker lets every folder through an included glob, so the name search drops folders itself.
fn has_included_glob(filter: &str) -> bool {
    filter
        .split(',')
        .map(str::trim)
        .any(|glob| !glob.is_empty() && !glob.starts_with('!'))
}

fn walk(builder: Option<WalkBuilder>, visit: impl Fn(DirEntry) -> WalkState + Sync) {
    let Some(builder) = builder else { return };

    builder.build_parallel().run(|| {
        Box::new(|result| match result {
            Ok(entry) => visit(entry),
            Err(_) => WalkState::Continue,
        })
    });
}

fn walk_with_searcher(
    builder: Option<WalkBuilder>,
    visit: impl Fn(&mut Searcher, DirEntry) -> WalkState + Sync,
) {
    let Some(builder) = builder else { return };

    builder.build_parallel().run(|| {
        let mut searcher = SearcherBuilder::new()
            .binary_detection(BinaryDetection::quit(b'\x00'))
            .line_terminator(LineTerminator::crlf())
            .line_number(true)
            .build();
        let visit = &visit;

        Box::new(move |result| match result {
            Ok(entry) => visit(&mut searcher, entry),
            Err(_) => WalkState::Continue,
        })
    });
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Mutex;

    use super::*;

    fn project() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();

        fs::write(folder.path().join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(
            folder.path().join("useEngine.ts"),
            "import x from 'y';\n\nexport function useEngine() {\n  return useEngine;\n}\n",
        )
        .unwrap();
        fs::write(
            folder.path().join("Unit1.pas"),
            "unit Unit1;\r\nprocedure UseEngineNow;\r\n",
        )
        .unwrap();
        fs::write(folder.path().join("image.bin"), b"useEngine\x00\x01\x02").unwrap();
        fs::create_dir(folder.path().join("node_modules")).unwrap();
        fs::write(
            folder.path().join("node_modules").join("lib.ts"),
            "useEngine",
        )
        .unwrap();
        folder
    }

    fn content_query(folder: &tempfile::TempDir, pattern: &str) -> ContentQuery {
        ContentQuery {
            pattern: pattern.to_owned(),
            roots: vec![folder.path().to_string_lossy().into_owned()],
            filter: String::new(),
            is_case_sensitive: false,
            is_whole_word: false,
            is_regex: false,
        }
    }

    fn collect_content(query: &ContentQuery) -> Vec<FoundFile> {
        let found = Mutex::new(Vec::new());
        let emit = |event: SearchEvent| {
            if let SearchEvent::Found(file) = event {
                found.lock().unwrap().push(file);
            }
        };

        search_content(query, &emit, &|| true).unwrap();

        let mut found = found.into_inner().unwrap();
        found.sort_by(|left, right| left.name.cmp(&right.name));
        found
    }

    #[test]
    fn finds_lines_in_text_files_and_skips_binaries_and_ignored_folders() {
        let folder = project();
        let found = collect_content(&content_query(&folder, "useengine"));
        let names: Vec<_> = found.iter().map(|file| file.name.as_str()).collect();

        assert_eq!(names, ["Unit1.pas", "useEngine.ts"]);
        assert_eq!(
            found[1].hits.iter().map(|hit| hit.line).collect::<Vec<_>>(),
            [3, 4]
        );
        assert_eq!(found[0].hits[0].text, "procedure UseEngineNow;");
    }

    #[test]
    fn honors_case_and_whole_word() {
        let folder = project();
        let mut query = content_query(&folder, "useEngine");

        query.is_case_sensitive = true;
        assert_eq!(collect_content(&query).len(), 1);

        query.is_case_sensitive = false;
        query.is_whole_word = true;
        assert_eq!(collect_content(&query).len(), 1);
    }

    #[test]
    fn reports_a_bad_regex_instead_of_searching() {
        let folder = project();
        let mut query = content_query(&folder, "use(");

        query.is_regex = true;
        assert!(search_content(&query, &|_| {}, &|| true).is_err());

        query.is_regex = false;
        assert!(search_content(&query, &|_| {}, &|| true).is_ok());
    }

    #[test]
    fn ranges_are_utf16_offsets() {
        let matcher = RegexMatcherBuilder::new().build("x").unwrap();
        let hit = line_hit(&matcher, 1, "ação x\n");

        assert_eq!(hit.text, "ação x");
        assert_eq!(hit.ranges, [[5, 6]]);
    }

    #[test]
    fn finds_names_of_the_wanted_kind() {
        let folder = project();
        let query = NameQuery {
            text: "UNIT".to_owned(),
            roots: vec![folder.path().to_string_lossy().into_owned()],
            kind: FileKind::Code,
            filter: String::new(),
        };
        let found = Mutex::new(Vec::new());
        let emit = |event: SearchEvent| {
            if let SearchEvent::Found(file) = event {
                found.lock().unwrap().push(file.name);
            }
        };
        let summary = search_names(&query, &emit, &|| true).unwrap();

        assert_eq!(found.into_inner().unwrap(), ["Unit1.pas"]);
        assert_eq!(summary.files, 1);
    }

    #[test]
    fn stops_at_the_result_limit_and_says_so() {
        let folder = tempfile::tempdir().unwrap();

        for index in 0..=MAX_NAME_RESULTS {
            fs::write(folder.path().join(format!("report-{index}.txt")), "report").unwrap();
        }

        let names = NameQuery {
            text: "report".to_owned(),
            roots: vec![folder.path().to_string_lossy().into_owned()],
            kind: FileKind::All,
            filter: String::new(),
        };
        let found = AtomicUsize::new(0);
        let emit = |_: SearchEvent| {
            found.fetch_add(1, Ordering::Relaxed);
        };
        let summary = search_names(&names, &emit, &|| true).unwrap();

        assert_eq!(found.load(Ordering::Relaxed), MAX_NAME_RESULTS);
        assert_eq!(summary.files, MAX_NAME_RESULTS);
        assert!(summary.is_truncated);
        assert!(
            search_content(&content_query(&folder, "report"), &|_| {}, &|| true)
                .unwrap()
                .is_truncated
        );
    }

    fn content_names(query: &ContentQuery) -> Vec<String> {
        collect_content(query)
            .into_iter()
            .map(|file| file.name)
            .collect()
    }

    #[test]
    fn the_filter_keeps_matching_files_and_drops_excluded_ones() {
        let folder = project();
        let mut query = content_query(&folder, "useengine");

        query.filter = "*.PAS".to_owned();
        assert_eq!(content_names(&query), ["Unit1.pas"]);

        query.filter = " *.ts , *.pas ".to_owned();
        assert_eq!(content_names(&query), ["Unit1.pas", "useEngine.ts"]);

        query.filter = "!*.pas".to_owned();
        assert_eq!(content_names(&query), ["useEngine.ts"]);
    }

    #[test]
    fn the_filter_takes_the_files_of_a_named_folder() {
        let folder = project();
        let components = folder.path().join("src").join("components");
        fs::create_dir_all(&components).unwrap();
        fs::write(components.join("Engine.ts"), "useEngine").unwrap();
        let mut query = content_query(&folder, "useengine");

        query.filter = "src/components".to_owned();
        assert_eq!(content_names(&query), ["Engine.ts"]);
    }

    #[test]
    fn a_line_end_matches_before_a_windows_line_break() {
        let folder = project();
        let mut query = content_query(&folder, "UseEngineNow;$");

        query.is_regex = true;
        assert_eq!(content_names(&query), ["Unit1.pas"]);
    }

    #[test]
    fn a_root_inside_another_is_walked_once() {
        let folder = project();
        let mut query = content_query(&folder, "useengine");
        let root = query.roots[0].clone();
        query.roots = vec![format!("{root}\\"), root.clone(), root.to_uppercase()];

        assert_eq!(content_names(&query), ["Unit1.pas", "useEngine.ts"]);
        let nested = [format!("{root}\\node_modules"), root.clone()];
        assert_eq!(outermost_roots(&nested), [&root]);
    }

    #[test]
    fn the_filter_applies_to_name_searches() {
        let folder = project();
        fs::create_dir(folder.path().join("engine-parts")).unwrap();
        let query = NameQuery {
            text: "engine".to_owned(),
            roots: vec![folder.path().to_string_lossy().into_owned()],
            kind: FileKind::All,
            filter: "*.ts".to_owned(),
        };
        let found = Mutex::new(Vec::new());
        let emit = |event: SearchEvent| {
            if let SearchEvent::Found(file) = event {
                found.lock().unwrap().push(file.name);
            }
        };

        search_names(&query, &emit, &|| true).unwrap();
        assert_eq!(found.into_inner().unwrap(), ["useEngine.ts"]);
    }

    #[test]
    fn reports_a_bad_filter_instead_of_searching() {
        let folder = project();
        let mut query = content_query(&folder, "useengine");

        query.filter = "*.[".to_owned();
        assert_eq!(
            search_content(&query, &|_| {}, &|| true).unwrap_err(),
            "invalid-filter"
        );
    }

    #[test]
    fn a_newer_search_stops_the_older_one() {
        let generation = SearchGeneration::default();
        let first = generation.start();
        let second = generation.start();

        assert!(!generation.is_current(first));
        assert!(generation.is_current(second));
    }
}
