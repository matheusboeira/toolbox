use std::cmp::Ordering;

use crate::line_edit::{LineEdit, LineRange};

const MAX_DIFF_CELLS: usize = 2_000_000;
const COMMENT_STARTS: [&str; 3] = ["//", "/*", "*"];

/// `*_end` is exclusive. Lines outside hunks are the same in both texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hunk {
    built_first: usize,
    built_end: usize,
    typed_first: usize,
    typed_end: usize,
}

impl Hunk {
    fn shifted(self, start: usize) -> Self {
        Self {
            built_first: self.built_first + start,
            built_end: self.built_end + start,
            typed_first: self.typed_first + start,
            typed_end: self.typed_end + start,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHunk {
    pub range: LineRange,
    pub text: String,
}

struct CommonLengths {
    table: Vec<u32>,
    width: usize,
}

impl CommonLengths {
    fn new(built: &[String], typed: &[String]) -> Self {
        let width = typed.len() + 1;
        let mut lengths = Self {
            table: vec![0; (built.len() + 1) * width],
            width,
        };
        for built_index in (0..built.len()).rev() {
            for typed_index in (0..typed.len()).rev() {
                lengths.table[built_index * width + typed_index] =
                    if built[built_index] == typed[typed_index] {
                        lengths.at(built_index + 1, typed_index + 1) + 1
                    } else {
                        lengths
                            .at(built_index + 1, typed_index)
                            .max(lengths.at(built_index, typed_index + 1))
                    };
            }
        }
        lengths
    }

    fn at(&self, built_index: usize, typed_index: usize) -> u32 {
        self.table[built_index * self.width + typed_index]
    }
}

fn step_at(
    built: &[String],
    typed: &[String],
    common: &CommonLengths,
    at: (usize, usize),
) -> (usize, usize) {
    let (built_index, typed_index) = at;
    if built_index < built.len() && typed.get(typed_index) == Some(&built[built_index]) {
        return (1, 1);
    }
    let is_removal = typed_index >= typed.len()
        || (built_index < built.len()
            && common.at(built_index + 1, typed_index) >= common.at(built_index, typed_index + 1));
    if is_removal { (1, 0) } else { (0, 1) }
}

fn compared_hunks(built: &[String], typed: &[String]) -> Vec<Hunk> {
    let common = CommonLengths::new(built, typed);
    let mut hunks = Vec::new();
    let (mut built_index, mut typed_index) = (0, 0);
    while built_index < built.len() || typed_index < typed.len() {
        let (built_step, typed_step) = step_at(built, typed, &common, (built_index, typed_index));
        if built_step != typed_step {
            hunks.push(Hunk {
                built_first: built_index,
                built_end: built_index + built_step,
                typed_first: typed_index,
                typed_end: typed_index + typed_step,
            });
        }
        built_index += built_step;
        typed_index += typed_step;
    }
    merged(hunks)
}

/// shortcut: a changed middle past `MAX_DIFF_CELLS` is one hunk, use a linear-space diff if big files need finer ones.
fn diff_hunks(built: &[String], typed: &[String]) -> Vec<Hunk> {
    let shorter = built.len().min(typed.len());
    let start = (0..shorter)
        .find(|&index| built[index] != typed[index])
        .unwrap_or(shorter);
    let end = (0..shorter - start)
        .find(|&index| built[built.len() - 1 - index] != typed[typed.len() - 1 - index])
        .unwrap_or(shorter - start);
    let built_middle = &built[start..built.len() - end];
    let typed_middle = &typed[start..typed.len() - end];
    if built_middle.is_empty() && typed_middle.is_empty() {
        return Vec::new();
    }
    if built_middle.len() * typed_middle.len() > MAX_DIFF_CELLS {
        return vec![Hunk {
            built_first: start,
            built_end: start + built_middle.len(),
            typed_first: start,
            typed_end: start + typed_middle.len(),
        }];
    }
    compared_hunks(built_middle, typed_middle)
        .into_iter()
        .map(|hunk| hunk.shifted(start))
        .collect()
}

/// Hunks that touch become one, so growing a hunk by a line only ever takes a line both texts share.
fn merged(mut hunks: Vec<Hunk>) -> Vec<Hunk> {
    hunks.sort_by_key(|hunk| hunk.built_first);
    let mut joined: Vec<Hunk> = Vec::new();
    for hunk in hunks {
        match joined.last_mut() {
            Some(last) if hunk.built_first <= last.built_end => {
                last.built_end = last.built_end.max(hunk.built_end);
                last.typed_end = last.typed_end.max(hunk.typed_end);
            }
            _ => joined.push(hunk),
        }
    }
    joined
}

fn has_code(line: &str) -> bool {
    let trimmed = line.trim_start();
    !trimmed.is_empty()
        && !COMMENT_STARTS
            .iter()
            .any(|start| trimmed.starts_with(start))
}

/// A hunk needs a line of code, which the compiler maps (an added line borrows the one above), and has to cover
/// every earlier edit it touches, whose lines on disk it takes over.
fn growth_of(hunk: Hunk, built: &[String], edits: &[LineEdit]) -> Ordering {
    let is_coded = built[hunk.built_first..hunk.built_end]
        .iter()
        .any(|line| has_code(line));
    let crosses =
        |line: usize| move |edit: &LineEdit| edit.first_line < line && edit.range().last >= line;
    if !is_coded && hunk.built_first > 0 {
        return Ordering::Less;
    }
    if !is_coded {
        return if hunk.built_end < built.len() {
            Ordering::Greater
        } else {
            Ordering::Equal
        };
    }
    if edits.iter().any(crosses(hunk.built_first)) {
        return Ordering::Less;
    }
    if edits.iter().any(crosses(hunk.built_end)) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn grown(hunk: Hunk, growth: Ordering) -> Hunk {
    match growth {
        Ordering::Less => Hunk {
            built_first: hunk.built_first - 1,
            typed_first: hunk.typed_first - 1,
            ..hunk
        },
        Ordering::Greater => Hunk {
            built_end: hunk.built_end + 1,
            typed_end: hunk.typed_end + 1,
            ..hunk
        },
        Ordering::Equal => hunk,
    }
}

/// The stretches of the built lines the typed file changes, each as one block edit; `edits` are the file's earlier
/// ones, all laid over the same built lines. A hunk that only adds lines to an empty file has no line to sit on and
/// is left out.
pub fn file_hunks(built: &[String], typed: &[String], edits: &[LineEdit]) -> Vec<FileHunk> {
    let mut hunks = merged(diff_hunks(built, typed));
    while let Some(index) = hunks
        .iter()
        .position(|&hunk| growth_of(hunk, built, edits) != Ordering::Equal)
    {
        hunks[index] = grown(hunks[index], growth_of(hunks[index], built, edits));
        hunks = merged(hunks);
    }
    hunks
        .into_iter()
        .filter(|hunk| hunk.built_end > hunk.built_first)
        .map(|hunk| FileHunk {
            range: LineRange {
                first: hunk.built_first,
                last: hunk.built_end - 1,
            },
            text: typed[hunk.typed_first..hunk.typed_end].join("\n"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line_edit::GeneratedRegion;

    fn built() -> Vec<String> {
        [
            "import a from \"a\";",
            "",
            "function run() {",
            "  a();",
            "  return 1;",
            "}",
            "",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn with(lines: &[String], index: usize, line: &str) -> Vec<String> {
        let mut changed = lines.to_vec();
        changed[index] = line.to_owned();
        changed
    }

    fn hunk(first: usize, last: usize, text: &str) -> FileHunk {
        FileHunk {
            range: LineRange { first, last },
            text: text.to_owned(),
        }
    }

    fn edit(first_line: usize, compiled: &[&str], text: &str) -> LineEdit {
        LineEdit {
            source_url: "app.ts".to_owned(),
            script_url: "app.js".to_owned(),
            first_line,
            compiled_lines: compiled.iter().map(|line| (*line).to_owned()).collect(),
            saved_lines: compiled
                .iter()
                .map(|line| Some((*line).to_owned()))
                .collect(),
            text: text.to_owned(),
            region: GeneratedRegion {
                start_line: 0,
                start_column: 0,
                end_line: 0,
                end_column: 0,
            },
            compiled: None,
        }
    }

    #[test]
    fn finds_nothing_in_an_unchanged_file() {
        assert!(file_hunks(&built(), &built(), &[]).is_empty());
    }

    #[test]
    fn keeps_separate_changes_apart() {
        let typed = with(&with(&built(), 0, "import b from \"b\";"), 4, "  return 2;");
        assert_eq!(
            file_hunks(&built(), &typed, &[]),
            [
                hunk(0, 0, "import b from \"b\";"),
                hunk(4, 4, "  return 2;")
            ]
        );
    }

    #[test]
    fn gives_an_added_line_the_code_line_above_it() {
        let mut typed = built();
        typed.insert(4, "  b();".to_owned());
        assert_eq!(
            file_hunks(&built(), &typed, &[]),
            [hunk(3, 3, "  a();\n  b();")]
        );
    }

    #[test]
    fn passes_blank_lines_on_the_way_to_code() {
        let mut typed = built();
        typed.splice(1..1, [String::new(), "const x = 1;".to_owned()]);
        assert_eq!(
            file_hunks(&built(), &typed, &[]),
            [hunk(0, 1, "import a from \"a\";\n\nconst x = 1;\n")]
        );
    }

    #[test]
    fn removes_lines() {
        let mut typed = built();
        typed.remove(3);
        assert_eq!(file_hunks(&built(), &typed, &[]), [hunk(3, 3, "")]);
    }

    #[test]
    fn grows_over_the_earlier_edits_it_touches() {
        let typed = with(&built(), 4, "  return 3;");
        let edits = [edit(3, &["  a();", "  return 1;"], "x")];
        assert_eq!(
            file_hunks(&built(), &typed, &edits),
            [hunk(3, 4, "  a();\n  return 3;")]
        );
    }
}
