use std::{collections::HashMap, ops::Range};

use toolbox_core::search::FoundFile;

/// A file, or one of its matched lines (`hit_index`), as the result list shows them: each file before its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultRow {
    pub file_index: usize,
    pub hit_index: Option<usize>,
}

pub fn result_rows(files: &[FoundFile]) -> Vec<ResultRow> {
    files
        .iter()
        .enumerate()
        .flat_map(|(file_index, file)| {
            let hits = (0..file.hits.len()).map(move |hit_index| ResultRow {
                file_index,
                hit_index: Some(hit_index),
            });
            std::iter::once(ResultRow {
                file_index,
                hit_index: None,
            })
            .chain(hits)
        })
        .collect()
}

/// `folder` is relative to the search folder holding the file, the deepest when they nest; `root_name` names that
/// folder, or is `None` when none holds it.
#[derive(Debug, PartialEq, Eq)]
pub struct FilePlace {
    pub root_name: Option<String>,
    pub folder: String,
}

pub fn folder_of(path: &str) -> &str {
    path.rfind('\\').map_or("", |end| &path[..end])
}

fn without_trailing_slash(path: &str) -> &str {
    path.trim_end_matches('\\')
}

fn is_inside(folder: &str, root: &str) -> bool {
    let folder = folder.to_lowercase();
    let root = without_trailing_slash(root).to_lowercase();

    folder == root || folder.starts_with(&format!("{root}\\"))
}

/// The deepest of `roots` holding the file, as `roots` spells it.
fn root_of<'a>(path: &str, roots: &'a [String]) -> Option<&'a String> {
    let folder = folder_of(path);

    roots
        .iter()
        .filter(|root| is_inside(folder, root))
        .max_by_key(|root| without_trailing_slash(root).len())
}

pub fn place_of(path: &str, roots: &[String]) -> FilePlace {
    let folder = folder_of(path);
    let Some(root) = root_of(path, roots) else {
        return FilePlace {
            root_name: None,
            folder: folder.to_owned(),
        };
    };
    let root = without_trailing_slash(root);

    FilePlace {
        root_name: root.rsplit('\\').next().map(str::to_owned),
        folder: folder.get(root.len() + 1..).unwrap_or_default().to_owned(),
    }
}

/// How many of the files each search folder holds, keyed by the folder as `roots` spells it.
pub fn files_per_root(files: &[FoundFile], roots: &[String]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for root in files.iter().filter_map(|file| root_of(&file.path, roots)) {
        *counts.entry(root.clone()).or_insert(0) += 1;
    }

    counts
}

/// The search sends ranges in UTF-16 units, as JavaScript indexes strings; GPUI draws by byte.
pub fn byte_ranges(text: &str, utf16_ranges: &[[u32; 2]]) -> Vec<Range<usize>> {
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (byte, character) in text.char_indices() {
        offsets.extend(std::iter::repeat_n(byte, character.len_utf16()));
    }
    offsets.push(text.len());
    let byte_at = |unit: u32| offsets.get(unit as usize).copied().unwrap_or(text.len());

    utf16_ranges
        .iter()
        .map(|[start, end]| byte_at(*start)..byte_at(*end))
        .filter(|range| !range.is_empty())
        .collect()
}

/// The width of a tab, the web UI's `TAB_SIZE`: GPUI draws a tab as one narrow glyph.
pub const TAB_SIZE: usize = 4;

/// Past this, a line is shown cut: a minified line of megabytes would take the frame to lay out.
pub const MAX_SHOWN_LINE_BYTES: usize = 10_000;

/// The text with its tabs as spaces, cut at `MAX_SHOWN_LINE_BYTES`, and the byte ranges moved to match.
pub fn expand_tabs(text: &str, ranges: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    let text = &text[..text.floor_char_boundary(MAX_SHOWN_LINE_BYTES.min(text.len()))];
    if !text.contains('\t') {
        let end = text.len();
        let ranges = ranges
            .iter()
            .map(|range| range.start.min(end)..range.end.min(end))
            .collect();
        return (text.to_owned(), ranges);
    }
    let mut expanded = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for character in text.chars() {
        offsets.extend(std::iter::repeat_n(expanded.len(), character.len_utf8()));
        if character == '\t' {
            expanded.extend(std::iter::repeat_n(' ', TAB_SIZE));
        } else {
            expanded.push(character);
        }
    }
    offsets.push(expanded.len());
    let moved = |byte: usize| offsets.get(byte).copied().unwrap_or(expanded.len());
    let ranges = ranges
        .iter()
        .map(|range| moved(range.start)..moved(range.end))
        .collect();

    (expanded, ranges)
}

/// The width of a line in characters, its tabs counted as `TAB_SIZE`.
pub fn line_width(line: &str) -> usize {
    line.chars().count() + line.matches('\t').count() * (TAB_SIZE - 1)
}

#[cfg(test)]
mod tests {
    use toolbox_core::search::LineHit;

    use super::*;

    #[test]
    fn cuts_a_very_long_line() {
        let line = "ã".repeat(MAX_SHOWN_LINE_BYTES);
        let (shown, ranges) = expand_tabs(&line, &[0..2, 0..line.len()]);

        assert!(shown.len() <= MAX_SHOWN_LINE_BYTES);
        assert_eq!(ranges, [0..2, 0..shown.len()]);
    }

    fn file(path: &str, lines: &[u64]) -> FoundFile {
        FoundFile {
            path: path.to_owned(),
            name: path.rsplit('\\').next().unwrap_or_default().to_owned(),
            size: 1,
            modified_ms: 0,
            hits: lines
                .iter()
                .map(|line| LineHit {
                    line: *line,
                    text: String::new(),
                    ranges: Vec::new(),
                })
                .collect(),
        }
    }

    fn roots() -> Vec<String> {
        [r"C:\Projects", r"C:\Projects\toolbox\", r"D:\"]
            .map(str::to_owned)
            .to_vec()
    }

    fn place(root_name: Option<&str>, folder: &str) -> FilePlace {
        FilePlace {
            root_name: root_name.map(str::to_owned),
            folder: folder.to_owned(),
        }
    }

    #[test]
    fn puts_each_file_before_its_matched_lines() {
        let row = |file_index, hit_index| ResultRow {
            file_index,
            hit_index,
        };

        assert_eq!(
            result_rows(&[file(r"C:\a.ts", &[3, 4]), file(r"C:\b.exe", &[])]),
            [row(0, None), row(0, Some(0)), row(0, Some(1)), row(1, None)]
        );
    }

    #[test]
    fn names_the_deepest_search_folder_holding_the_file_and_the_path_below_it() {
        assert_eq!(
            place_of(r"C:\Projects\toolbox\src\App.tsx", &roots()),
            place(Some("toolbox"), "src")
        );
        assert_eq!(
            place_of(r"c:\projects\notes.md", &roots()),
            place(Some("Projects"), "")
        );
        assert_eq!(
            place_of(r"D:\games\run.exe", &roots()),
            place(Some("D:"), "games")
        );
    }

    #[test]
    fn keeps_the_full_folder_when_no_search_folder_holds_the_file() {
        assert_eq!(
            place_of(r"E:\other\file.txt", &roots()),
            place(None, r"E:\other")
        );
        assert_eq!(
            place_of(r"C:\ProjectsOld\a.txt", &roots()),
            place(None, r"C:\ProjectsOld")
        );
    }

    #[test]
    fn counts_each_file_once_in_the_deepest_search_folder_holding_it() {
        let found = [
            r"C:\Projects\toolbox\a.ts",
            r"C:\Projects\b.ts",
            r"c:\projects\c.ts",
            r"E:\d.ts",
        ]
        .map(|path| file(path, &[]));

        assert_eq!(
            files_per_root(&found, &roots()),
            HashMap::from([
                (r"C:\Projects\toolbox\".to_owned(), 1),
                (r"C:\Projects".to_owned(), 2)
            ])
        );
    }

    #[test]
    fn turns_utf16_ranges_into_byte_ranges() {
        assert_eq!(byte_ranges("ação ok", &[[5, 7]]), vec![7..9]);
        assert_eq!(byte_ranges("😀ab", &[[2, 3]]), vec![4..5]);
    }

    #[test]
    fn expands_tabs_and_moves_the_ranges_after_them() {
        let (text, ranges) = expand_tabs("\tlet x", &[1..4, 5..6]);

        assert_eq!(text, "    let x");
        assert_eq!(ranges, vec![4..7, 8..9]);
        assert_eq!(line_width("\tab"), 6);
    }
}
