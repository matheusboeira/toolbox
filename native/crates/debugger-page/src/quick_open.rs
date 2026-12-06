use std::{collections::HashSet, ops::Range};

use crate::urls::{is_library_source, path_of};

pub const MAX_QUICK_OPEN_FILES: usize = 50;
/// The typed characters together, anywhere, beat them scattered, even over the file name.
const CONTIGUOUS_BONUS: f32 = 1000.;
const WORD_START_BONUS: f32 = 10.;
/// Among matches alike, one in the file name beats one that needs the folders, and the project's own file beats a
/// dependency's.
const NAME_BONUS: f32 = 100.;
const LIBRARY_PENALTY: f32 = 50.;
const WORD_SEPARATORS: [char; 6] = [' ', '/', '\\', '.', '_', '-'];

/// `ranges` are byte ranges of the matched characters. A higher `score` is a better match.
#[derive(Debug, PartialEq)]
pub struct FuzzyMatch {
    pub score: f32,
    pub ranges: Vec<Range<usize>>,
}

/// `ranges` mark the characters of `name` the query matched.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickOpenFile {
    pub url: String,
    pub name: String,
    pub folder: String,
    pub ranges: Vec<Range<usize>>,
}

/// shortcut: folds case only, so "codigo" does not find "Código" as in the web UI; fold accents when names need it.
fn folded(character: char) -> char {
    character.to_lowercase().next().unwrap_or(character)
}

fn is_word_start(characters: &[(usize, char)], index: usize) -> bool {
    let Some(&(_, before)) = index.checked_sub(1).and_then(|at| characters.get(at)) else {
        return true;
    };
    let character = characters[index].1;
    WORD_SEPARATORS.contains(&before) || (character.is_uppercase() && !before.is_uppercase())
}

fn contiguous_at(haystack: &[char], needle: &[char]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn scattered_positions(haystack: &[char], needle: &[char]) -> Option<Vec<usize>> {
    let mut from = 0;
    needle
        .iter()
        .map(|wanted| {
            let found = from
                + haystack[from..]
                    .iter()
                    .position(|character| character == wanted)?;
            from = found + 1;
            Some(found)
        })
        .collect()
}

fn byte_ranges(characters: &[(usize, char)], positions: &[usize]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for &position in positions {
        let (start, character) = characters[position];
        let end = start + character.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// The typed characters must appear in order. A run of them together wins over scattered ones, and characters that
/// start a word (after a slash, a dot, a capital) count more, so "uau" finds `useAuth.ts` before `queue.ts`.
pub fn fuzzy_match(query: &str, text: &str) -> Option<FuzzyMatch> {
    let needle: Vec<char> = query.chars().filter(|&c| c != ' ').map(folded).collect();
    if needle.is_empty() {
        return Some(FuzzyMatch {
            score: 0.,
            ranges: Vec::new(),
        });
    }
    let characters: Vec<(usize, char)> = text.char_indices().collect();
    let haystack: Vec<char> = characters.iter().map(|&(_, c)| folded(c)).collect();
    let length = characters.len() as f32;
    if let Some(at) = contiguous_at(&haystack, &needle) {
        let bonus = CONTIGUOUS_BONUS
            + f32::from(u8::from(is_word_start(&characters, at))) * WORD_START_BONUS;
        let positions: Vec<usize> = (at..at + needle.len()).collect();
        return Some(FuzzyMatch {
            score: bonus - at as f32 / length,
            ranges: byte_ranges(&characters, &positions),
        });
    }
    let positions = scattered_positions(&haystack, &needle)?;
    let word_starts = positions
        .iter()
        .filter(|&&position| is_word_start(&characters, position))
        .count();
    let spread = positions
        .last()
        .zip(positions.first())
        .map_or(0, |(last, first)| last - first);
    Some(FuzzyMatch {
        score: word_starts as f32 * WORD_START_BONUS - spread as f32 / length,
        ranges: byte_ranges(&characters, &positions),
    })
}

fn file_of(url: &str) -> QuickOpenFile {
    let path = path_of(url);
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
    QuickOpenFile {
        url: url.to_owned(),
        name: name.to_owned(),
        folder: folder.trim_start_matches('/').to_owned(),
        ranges: Vec::new(),
    }
}

fn scored(query: &str, url: &str) -> Option<(f32, QuickOpenFile)> {
    let file = file_of(url);
    let penalty = if is_library_source(url) {
        LIBRARY_PENALTY
    } else {
        0.
    };
    if let Some(by_name) = fuzzy_match(query, &file.name) {
        let score = by_name.score + NAME_BONUS - penalty;
        return Some((
            score,
            QuickOpenFile {
                ranges: by_name.ranges,
                ..file
            },
        ));
    }
    let by_path = fuzzy_match(query, &format!("{}/{}", file.folder, file.name))?;
    Some((by_path.score - penalty, file))
}

/// Ctrl+P's files without the dependencies', and whether one of those matches the query better than any shown.
#[derive(Debug, PartialEq)]
pub struct ProjectFiles {
    pub files: Vec<QuickOpenFile>,
    pub has_better_hidden: bool,
}

pub fn project_files<'a>(
    query: &str,
    urls: impl IntoIterator<Item = &'a str>,
    recent: &[String],
) -> ProjectFiles {
    let (libraries, own): (Vec<&str>, Vec<&str>) =
        urls.into_iter().partition(|url| is_library_source(url));
    let own_recent: Vec<String> = recent
        .iter()
        .filter(|url| !is_library_source(url))
        .cloned()
        .collect();
    let best = |urls: &[&str]| {
        urls.iter()
            .filter_map(|url| scored(query, url))
            .map(|(score, _)| score)
            .reduce(f32::max)
    };
    ProjectFiles {
        has_better_hidden: !query.trim().is_empty() && best(&libraries) > best(&own),
        files: quick_open_files(query, own, &own_recent),
    }
}

/// With nothing typed, the files visited last come first, then the project's own files by path.
pub fn quick_open_files<'a>(
    query: &str,
    urls: impl IntoIterator<Item = &'a str>,
    recent: &[String],
) -> Vec<QuickOpenFile> {
    let mut seen = HashSet::new();
    let unique: Vec<&str> = urls.into_iter().filter(|url| seen.insert(*url)).collect();
    if query.trim().is_empty() {
        let mut rest: Vec<&str> = unique
            .into_iter()
            .filter(|url| !recent.iter().any(|visited| visited == url) && !is_library_source(url))
            .collect();
        rest.sort_by_cached_key(|url| path_of(url));
        let ordered = recent.iter().map(String::as_str).chain(rest);
        return ordered.take(MAX_QUICK_OPEN_FILES).map(file_of).collect();
    }
    let mut found: Vec<(f32, QuickOpenFile)> = unique
        .into_iter()
        .filter_map(|url| scored(query, url))
        .collect();
    found.sort_by(|(left, _), (right, _)| right.total_cmp(left));
    found
        .into_iter()
        .take(MAX_QUICK_OPEN_FILES)
        .map(|(_, file)| file)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "http://localhost:5173/src/App.tsx";
    const AUTH: &str = "http://localhost:5173/src/hooks/useAuth.ts";
    const QUEUE: &str = "http://localhost:5173/src/lib/queue.ts";
    const REACT: &str = "http://localhost:5173/node_modules/.vite/deps/react.js";

    fn spans(query: &str, text: &str) -> Option<Vec<(usize, usize)>> {
        let found = fuzzy_match(query, text)?;
        Some(
            found
                .ranges
                .iter()
                .map(|range| (range.start, range.end))
                .collect(),
        )
    }

    fn names(files: &[QuickOpenFile]) -> Vec<&str> {
        files.iter().map(|file| file.name.as_str()).collect()
    }

    #[test]
    fn prefers_runs_and_word_starts() {
        let auth = fuzzy_match("uau", "useAuth.ts").expect("a match");
        let queue = fuzzy_match("uau", "queue.ts");
        assert!(queue.is_none_or(|queue| auth.score > queue.score));
        assert_eq!(spans("auth", "useAuth.ts"), Some(vec![(3, 7)]));
        assert_eq!(spans("ua", "useAuth"), Some(vec![(0, 1), (3, 4)]));
        assert_eq!(fuzzy_match("xyz", "useAuth.ts"), None);
    }

    #[test]
    fn ranks_names_before_folders_and_libraries_last() {
        let urls = [REACT, QUEUE, AUTH, APP];
        assert_eq!(names(&quick_open_files("hooks", urls, &[])), ["useAuth.ts"]);
        assert_eq!(
            names(&quick_open_files("a", urls, &[])),
            ["App.tsx", "useAuth.ts", "react.js"]
        );
    }

    #[test]
    fn ranks_a_run_in_the_path_before_letters_scattered_over_a_name() {
        let scattered =
            "http://localhost:9090/src/routes/pages/docs/project-scope-management.routes.tsx";
        let library = "http://localhost:9090/node_modules/.pnpm/react-scan@0.4.3/node_modules/react-scan/dist/index.mjs";
        assert_eq!(
            names(&quick_open_files("react-scan", [scattered, library], &[])),
            ["index.mjs", "project-scope-management.routes.tsx"]
        );
    }

    #[test]
    fn leaves_dependencies_out_and_tells_when_one_matches_better() {
        let library = "http://localhost:9090/node_modules/.pnpm/react-scan@0.4.3/node_modules/react-scan/dist/index.mjs";
        let urls = [AUTH, APP, library];
        let recent = [library.to_owned(), AUTH.to_owned()];

        let scan = project_files("react-scan", urls, &recent);
        assert!(scan.files.iter().all(|file| file.url != library));
        assert!(scan.has_better_hidden);

        let auth = project_files("auth", urls, &recent);
        assert_eq!(names(&auth.files), ["useAuth.ts"]);
        assert!(!auth.has_better_hidden);

        let empty = project_files("", urls, &recent);
        assert_eq!(names(&empty.files), ["useAuth.ts", "App.tsx"]);
        assert!(!empty.has_better_hidden);
    }

    #[test]
    fn lists_recent_files_then_the_project_by_path_when_empty() {
        let urls = [REACT, QUEUE, AUTH, APP, AUTH];
        let recent = [QUEUE.to_owned()];
        assert_eq!(
            names(&quick_open_files(" ", urls, &recent)),
            ["queue.ts", "App.tsx", "useAuth.ts"]
        );
    }
}
