use std::collections::HashSet;

use grep_matcher::Matcher as _;
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use search_page::{ContentOptions, scope::FileScope, scope::globs_of};

use crate::{
    scripts::Source,
    urls::{is_library_source, path_of},
};

pub const MAX_SOURCE_HITS: usize = 150;

type PathMatcher = Box<dyn Fn(&str) -> bool>;

/// `line` counts from 0; `text` is the line without its indentation, and `ranges` are byte offsets in that text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceHit {
    pub line: u32,
    pub text: String,
    pub ranges: Vec<(usize, usize)>,
}

#[derive(Clone, Debug)]
pub struct SourceHits {
    pub url: String,
    pub hits: Vec<SourceHit>,
    /// Found in the project folder, in a file the page has not loaded yet.
    pub is_on_disk: bool,
}

/// `is_invalid_pattern` is set when the query is a regular expression that does not compile.
#[derive(Clone, Debug, Default)]
pub struct SourceSearch {
    pub files: Vec<SourceHits>,
    pub hit_count: usize,
    pub is_truncated: bool,
    pub is_invalid_pattern: bool,
}

/// A file's header, or one of its lines, both by index into `SourceSearch::files`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitRow {
    File { file: usize, is_open: bool },
    Hit { file: usize, hit: usize },
}

pub struct SourceQuery<'a> {
    pub text: &'a str,
    pub options: ContentOptions,
    pub scope: &'a FileScope,
}

/// The match the project folder search makes too: whole word wants a non-word character (or nothing) on each side.
pub fn text_pattern(query: &str, options: ContentOptions) -> Option<RegexMatcher> {
    let wanted = query.trim();
    if wanted.is_empty() {
        return None;
    }
    RegexMatcherBuilder::new()
        .case_insensitive(!options.is_case_sensitive)
        .word(options.is_whole_word)
        .fixed_strings(!options.is_regex)
        .build(wanted)
        .ok()
}

fn ranges_in(text: &str, pattern: &RegexMatcher) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let _ = pattern.find_iter(text.as_bytes(), |found| {
        if !found.is_empty() {
            ranges.push((found.start(), found.end()));
        }
        true
    });
    ranges
}

fn hits_in(source: &Source, pattern: &RegexMatcher) -> impl Iterator<Item = SourceHit> {
    source.lines.iter().enumerate().filter_map(|(line, text)| {
        let ranges = ranges_in(text, pattern);
        if ranges.is_empty() {
            return None;
        }
        let trimmed = text.trim_start();
        let indent = text.len() - trimmed.len();
        Some(SourceHit {
            line: line as u32,
            text: trimmed.to_owned(),
            ranges: ranges
                .into_iter()
                .map(|(start, end)| (start - indent, end - indent))
                .collect(),
        })
    })
}

fn wildcard_pattern(glob: &str) -> String {
    let mut pattern = String::new();
    let mut rest = glob;
    while let Some(next) = rest.chars().next() {
        let (piece, length) = match next {
            '*' if rest.starts_with("**/") => ("(.*/)?".to_owned(), 3),
            '*' if rest.starts_with("**") => (".*".to_owned(), 2),
            '*' => ("[^/]*".to_owned(), 1),
            '?' => ("[^/]".to_owned(), 1),
            other => (regex_escape(other), other.len_utf8()),
        };
        pattern.push_str(&piece);
        rest = &rest[length..];
    }
    pattern
}

fn regex_escape(character: char) -> String {
    if ".+^${}()|[]\\".contains(character) {
        format!("\\{character}")
    } else {
        character.to_string()
    }
}

fn case_insensitive(pattern: &str) -> Option<RegexMatcher> {
    RegexMatcherBuilder::new()
        .case_insensitive(true)
        .build(pattern)
        .ok()
}

/// A glob without `/` matches any folder or file name in the path; one with `/` matches from the root, and a folder
/// matches everything inside it.
fn glob_matcher(glob: &str) -> PathMatcher {
    let trimmed = glob
        .trim_start_matches("./")
        .trim_start_matches('/')
        .trim_end_matches('/');
    let pattern = wildcard_pattern(trimmed);
    if !glob.contains('/') {
        let Some(name) = case_insensitive(&format!("^{pattern}$")) else {
            return Box::new(|_| false);
        };
        return Box::new(move |path| {
            path.split('/')
                .any(|part| name.is_match(part.as_bytes()).unwrap_or(false))
        });
    }
    let Some(full) = case_insensitive(&format!("^{pattern}(/.*)?$")) else {
        return Box::new(|_| false);
    };
    Box::new(move |path| full.is_match(path.as_bytes()).unwrap_or(false))
}

fn matchers_of(list: &str) -> Vec<PathMatcher> {
    globs_of(list).into_iter().map(glob_matcher).collect()
}

pub fn scope_matcher(scope: &FileScope) -> impl Fn(&str) -> bool + use<> {
    let included = matchers_of(&scope.include);
    let excluded = matchers_of(&scope.exclude);
    move |url| {
        let path = path_of(url);
        let path = path.trim_start_matches('/');
        (included.is_empty() || included.iter().any(|matches| matches(path)))
            && !excluded.iter().any(|matches| matches(path))
    }
}

/// The page's own files in `sources` order, the libraries skipped, up to `MAX_SOURCE_HITS` lines.
pub fn search_sources<'a>(
    sources: impl Iterator<Item = &'a Source>,
    query: &SourceQuery,
) -> SourceSearch {
    let Some(pattern) = text_pattern(query.text, query.options) else {
        return SourceSearch {
            is_invalid_pattern: !query.text.trim().is_empty(),
            ..SourceSearch::default()
        };
    };
    let is_in_scope = scope_matcher(query.scope);
    let mut search = SourceSearch::default();
    for source in
        sources.filter(|source| !is_library_source(&source.url) && is_in_scope(&source.url))
    {
        let hits: Vec<SourceHit> = hits_in(source, &pattern)
            .take(MAX_SOURCE_HITS - search.hit_count)
            .collect();
        search.hit_count += hits.len();
        if !hits.is_empty() {
            search.files.push(SourceHits {
                url: source.url.clone(),
                hits,
                is_on_disk: false,
            });
        }
        if search.hit_count >= MAX_SOURCE_HITS {
            search.is_truncated = true;
            break;
        }
    }
    search
}

/// A collapsed file keeps its header, with the count, and hides its lines.
pub fn hit_rows(files: &[SourceHits], collapsed_urls: &HashSet<String>) -> Vec<HitRow> {
    files
        .iter()
        .enumerate()
        .flat_map(|(file, hits)| {
            let is_open = !collapsed_urls.contains(&hits.url);
            let shown = if is_open { hits.hits.len() } else { 0 };
            std::iter::once(HitRow::File { file, is_open })
                .chain((0..shown).map(move |hit| HitRow::Hit { file, hit }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN_TEXT: ContentOptions = ContentOptions {
        is_case_sensitive: false,
        is_whole_word: false,
        is_regex: false,
    };

    fn source(url: &str, lines: &[&str]) -> Source {
        Source {
            url: url.to_owned(),
            script_id: url.to_owned(),
            source_index: Some(0),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    fn auth() -> Source {
        source(
            "http://localhost:9090/src/auth.ts",
            &["const [token, setToken] = useState();"],
        )
    }

    fn login() -> Source {
        source(
            "http://localhost:9090/src/Login.tsx",
            &[
                "export function Login() {",
                "  const { setToken } = useAuth();",
                "    setToken(res.token); setToken(x);",
            ],
        )
    }

    fn search_with(sources: &[Source], text: &str, options: ContentOptions) -> SourceSearch {
        let scope = FileScope::default();
        let query = SourceQuery {
            text,
            options,
            scope: &scope,
        };
        search_sources(sources.iter(), &query)
    }

    fn search(sources: &[Source], text: &str) -> SourceSearch {
        search_with(sources, text, PLAIN_TEXT)
    }

    fn urls(search: &SourceSearch) -> Vec<&str> {
        search.files.iter().map(|file| file.url.as_str()).collect()
    }

    #[test]
    fn finds_every_line_with_the_term_skipping_libraries() {
        let library = source(
            "http://localhost:9090/node_modules/.vite/deps/react.js",
            &["setToken"],
        );
        let found = search(&[auth(), login(), library], "SETTOKEN");

        assert_eq!(urls(&found), [auth().url, login().url]);
        let lines: Vec<u32> = found.files[1].hits.iter().map(|hit| hit.line).collect();
        assert_eq!(lines, [1, 2]);
        assert_eq!(found.hit_count, 3);
        assert!(!found.is_truncated);
    }

    #[test]
    fn drops_the_indentation_and_moves_the_ranges_with_it() {
        let found = search(&[login()], "setToken");

        assert_eq!(
            found.files[0].hits[1],
            SourceHit {
                line: 2,
                text: "setToken(res.token); setToken(x);".to_owned(),
                ranges: vec![(0, 8), (21, 29)],
            }
        );
    }

    #[test]
    fn stops_at_the_limit_and_says_so() {
        let lines = vec!["x"; MAX_SOURCE_HITS + 5];
        let many = source("http://localhost:9090/src/many.ts", &lines);
        let found = search(&[many, auth()], "x");

        assert_eq!(found.hit_count, MAX_SOURCE_HITS);
        assert!(found.is_truncated);
    }

    #[test]
    fn finds_nothing_for_a_blank_query() {
        let found = search(&[login()], "  ");

        assert!(found.files.is_empty());
        assert!(!found.is_invalid_pattern);
    }

    fn lines_with(text: &str, options: ContentOptions) -> usize {
        search_with(&[login(), auth()], text, options).hit_count
    }

    #[test]
    fn tells_case_apart_only_when_asked() {
        let case_sensitive = ContentOptions {
            is_case_sensitive: true,
            ..PLAIN_TEXT
        };

        assert_eq!(lines_with("SETTOKEN", PLAIN_TEXT), 3);
        assert_eq!(lines_with("SETTOKEN", case_sensitive), 0);
    }

    #[test]
    fn takes_whole_words_only_when_asked() {
        let whole_word = ContentOptions {
            is_whole_word: true,
            ..PLAIN_TEXT
        };
        let whole_word_cased = ContentOptions {
            is_case_sensitive: true,
            ..whole_word
        };

        assert_eq!(lines_with("token", PLAIN_TEXT), 3);
        assert_eq!(lines_with("token", whole_word), 2);
        assert_eq!(lines_with("Token", whole_word_cased), 0);
    }

    #[test]
    fn reads_the_query_as_a_regular_expression_only_when_asked() {
        let regex = ContentOptions {
            is_regex: true,
            ..PLAIN_TEXT
        };

        assert_eq!(lines_with("set.oken\\(", PLAIN_TEXT), 0);
        assert_eq!(lines_with("set.oken\\(", regex), 1);
    }

    #[test]
    fn says_a_broken_regular_expression_is_invalid_instead_of_searching() {
        let regex = ContentOptions {
            is_regex: true,
            ..PLAIN_TEXT
        };

        assert!(search_with(&[login()], "use(", regex).is_invalid_pattern);
        assert!(!search(&[login()], "use(").is_invalid_pattern);
    }

    #[test]
    fn puts_a_header_before_the_lines_of_each_file() {
        let found = search(&[auth(), login()], "setToken");
        let rows = hit_rows(&found.files, &HashSet::new());

        assert_eq!(
            rows,
            [
                HitRow::File {
                    file: 0,
                    is_open: true
                },
                HitRow::Hit { file: 0, hit: 0 },
                HitRow::File {
                    file: 1,
                    is_open: true
                },
                HitRow::Hit { file: 1, hit: 0 },
                HitRow::Hit { file: 1, hit: 1 },
            ]
        );
    }

    #[test]
    fn hides_the_lines_of_a_collapsed_file_and_keeps_its_header() {
        let found = search(&[auth(), login()], "setToken");
        let rows = hit_rows(&found.files, &HashSet::from([login().url]));

        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[2],
            HitRow::File {
                file: 1,
                is_open: false
            }
        );
    }

    fn matches(include: &str, exclude: &str, path: &str) -> bool {
        let scope = FileScope {
            include: include.to_owned(),
            exclude: exclude.to_owned(),
        };
        scope_matcher(&scope)(&format!("http://localhost:9090/{path}"))
    }

    #[test]
    fn takes_every_file_when_both_lists_are_empty() {
        assert!(matches("", "", "src/App.tsx"));
    }

    #[test]
    fn matches_a_name_glob_in_any_folder() {
        assert!(matches("*.css, *.html", "", "src/styles/index.css"));
        assert!(!matches("*.css, *.html", "", "src/App.tsx"));
    }

    #[test]
    fn matches_a_folder_name_anywhere_and_a_path_from_the_root_with_everything_inside() {
        let path = "src/components/Form/Form.tsx";

        assert!(matches("components", "", path));
        assert!(matches("src/components", "", path));
        assert!(!matches("components/Form", "", path));
        assert!(matches("**/Form/*.tsx", "", path));
    }

    #[test]
    fn drops_excluded_files_even_when_included() {
        assert!(!matches("*.tsx", "*.test.tsx", "src/App.test.tsx"));
        assert!(matches("*.tsx", "*.test.tsx", "src/App.tsx"));
    }

    #[test]
    fn ignores_case_and_a_leading_dot_slash() {
        assert!(matches("./SRC/app.TSX", "", "src/App.tsx"));
    }

    #[test]
    fn searches_only_the_files_in_scope() {
        let scope = FileScope {
            include: "*.ts".to_owned(),
            exclude: String::new(),
        };
        let query = SourceQuery {
            text: "setToken",
            options: PLAIN_TEXT,
            scope: &scope,
        };
        let found = search_sources([auth(), login()].iter(), &query);

        assert_eq!(urls(&found), [auth().url]);
    }
}
