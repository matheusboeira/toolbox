use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    function_patch::PatchMapping,
    scripts::Source,
    source_map::{Mapping, byte_at_utf16, utf16_length},
};

/// A stretch of a generated script: lines count from 0, columns in UTF-16 units as source maps count them, and
/// `end_column` is exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedRegion {
    pub start_line: u32,
    pub start_column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub first: usize,
    pub last: usize,
}

/// One edited stretch of original lines. `compiled_lines` are the lines the script was built from and `saved_lines`
/// the lines on disk (`None` once a save removed the line); `text` is the stretch as edited, with any number of
/// lines; `region` is where its code sits in the script as built.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineEdit {
    pub source_url: String,
    pub script_url: String,
    pub first_line: usize,
    pub compiled_lines: Vec<String>,
    pub saved_lines: Vec<Option<String>>,
    pub text: String,
    pub region: GeneratedRegion,
    /// The edited function compiled, served in place of `text`: `region` is then the whole compiled function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compiled: Option<CompiledFunction>,
}

/// `mappings` lead to lines of the file as edited, counted from the file's start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompiledFunction {
    pub code: String,
    pub mappings: Vec<PatchMapping>,
}

impl LineEdit {
    /// What the app writes: at least one line, and a region that does not end before it starts. A file edited by
    /// hand may hold anything.
    pub fn is_well_formed(&self) -> bool {
        let region = &self.region;
        !self.compiled_lines.is_empty()
            && (region.start_line, region.start_column) <= (region.end_line, region.end_column)
    }

    pub fn range(&self) -> LineRange {
        LineRange {
            first: self.first_line,
            last: self.first_line + self.compiled_lines.len() - 1,
        }
    }

    pub fn overlaps(&self, range: LineRange) -> bool {
        self.first_line <= range.last && self.range().last >= range.first
    }

    /// The edit laid over its original lines, so the lines below keep their numbers: lines it added stay in its
    /// last line, and lines it removed are `None`.
    pub fn edited_rows(&self) -> Vec<Option<String>> {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let count = self.compiled_lines.len();
        if lines.len() <= count {
            let mut rows: Vec<Option<String>> =
                lines.iter().map(|line| Some((*line).to_owned())).collect();
            rows.resize(count, None);
            return rows;
        }
        let mut rows: Vec<Option<String>> = lines[..count - 1]
            .iter()
            .map(|line| Some((*line).to_owned()))
            .collect();
        rows.push(Some(lines[count - 1..].join("\n")));
        rows
    }

    fn changed_rows(&self) -> Vec<usize> {
        self.edited_rows()
            .iter()
            .enumerate()
            .filter(|(index, row)| self.saved_lines.get(*index) != Some(*row))
            .map(|(index, _)| index)
            .collect()
    }

    /// Typed back as built, the script needs no change here, whatever the disk holds.
    pub fn is_as_built(&self) -> bool {
        self.text == self.compiled_lines.join("\n")
    }

    pub fn has_changes(&self) -> bool {
        !self.changed_rows().is_empty()
    }

    /// Typed back as built and as on disk, an edit is gone: the script is as it was built.
    pub fn is_settled(&self) -> bool {
        self.text == self.compiled_lines.join("\n")
            && self
                .saved_lines
                .iter()
                .zip(&self.compiled_lines)
                .all(|(saved, compiled)| saved.as_deref() == Some(compiled.as_str()))
    }

    /// The edit typed back as built, which undoes it.
    pub fn typed_back(&self) -> Self {
        Self {
            text: self.compiled_lines.join("\n"),
            compiled: None,
            ..self.clone()
        }
    }
}

/// Numbered from 1, as the gutter shows them.
pub fn range_label(range: LineRange) -> String {
    if range.last > range.first {
        format!("{}–{}", range.first + 1, range.last + 1)
    } else {
        (range.first + 1).to_string()
    }
}

pub fn edit_at<'a>(edits: &'a [LineEdit], source_url: &str, line: usize) -> Option<&'a LineEdit> {
    edits.iter().find(|edit| {
        edit.source_url == source_url
            && edit.overlaps(LineRange {
                first: line,
                last: line,
            })
    })
}

pub fn is_line_changed(edits: &[LineEdit], source_url: &str, line: usize) -> bool {
    edit_at(edits, source_url, line)
        .is_some_and(|edit| edit.changed_rows().contains(&(line - edit.first_line)))
}

/// The range as the editor shows it: each edit inside it as typed, not as laid over its lines.
pub fn range_text(
    lines: &[String],
    edits: &[LineEdit],
    source_url: &str,
    range: LineRange,
) -> String {
    let mut pieces = Vec::new();
    let mut line = range.first;
    while line <= range.last {
        match edit_at(edits, source_url, line) {
            Some(edit) => {
                pieces.push(edit.text.clone());
                line = edit.range().last;
            }
            None => pieces.push(lines.get(line).cloned().unwrap_or_default()),
        }
        line += 1;
    }
    pieces.join("\n")
}

/// The lines on disk for a range: those of the edits it replaces, the built ones elsewhere.
pub fn saved_lines_of(
    edits: &[LineEdit],
    source_url: &str,
    range: LineRange,
    compiled_lines: &[String],
) -> Vec<Option<String>> {
    compiled_lines
        .iter()
        .enumerate()
        .map(
            |(index, compiled)| match edit_at(edits, source_url, range.first + index) {
                None => Some(compiled.clone()),
                Some(edit) => edit
                    .saved_lines
                    .get(range.first + index - edit.first_line)
                    .cloned()
                    .flatten(),
            },
        )
        .collect()
}

pub fn without_overlapping(
    edits: &[LineEdit],
    source_url: &str,
    range: LineRange,
) -> Vec<LineEdit> {
    edits
        .iter()
        .filter(|edit| edit.source_url != source_url || !edit.overlaps(range))
        .cloned()
        .collect()
}

/// Vite maps the end of an original line to column 0 of the generated line after it, repeating the line's last
/// original position; that spot holds none of the line's code.
fn without_line_end_mark<'a>(mappings: &[Mapping], indexes: &'a [usize]) -> &'a [usize] {
    let [.., before, last] = indexes else {
        return indexes;
    };
    let (last, before) = (mappings[*last], mappings[*before]);
    let is_mark = last.generated_column == 0
        && last.generated_line > before.generated_line
        && last.original_line == before.original_line
        && last.original_column == before.original_column;
    if is_mark {
        &indexes[..indexes.len() - 1]
    } else {
        indexes
    }
}

fn line_length(line: &str) -> u32 {
    utf16_length(line.strip_suffix('\r').unwrap_or(line))
}

fn region_of_indexes(
    mappings: &[Mapping],
    indexes: &[usize],
    generated_lines: &[String],
) -> Option<GeneratedRegion> {
    let (&first_index, &last_index) = (indexes.first()?, indexes.last()?);
    if last_index - first_index + 1 != indexes.len() {
        return None;
    }
    let (first, last) = (mappings[first_index], mappings[last_index]);
    let line_end = generated_lines
        .get(last.generated_line as usize)
        .map_or(0, |line| line_length(line));
    let end_column = mappings
        .get(last_index + 1)
        .filter(|next| next.generated_line == last.generated_line)
        .map_or(line_end, |next| next.generated_column);
    Some(GeneratedRegion {
        start_line: first.generated_line,
        start_column: first.generated_column,
        end_line: last.generated_line,
        end_column,
    })
}

/// The generated code of each range of original lines, when it compiled to one stretch that holds nothing else; one
/// pass over the mappings for all ranges, since a large bundle has millions.
pub fn generated_regions(
    mappings: &[Mapping],
    source_index: usize,
    ranges: &[LineRange],
    generated_lines: &[String],
) -> Vec<Option<GeneratedRegion>> {
    let mut indexes = vec![Vec::new(); ranges.len()];
    for (index, mapping) in mappings.iter().enumerate() {
        if mapping.source_index != source_index {
            continue;
        }
        let line = mapping.original_line as usize;
        if let Some(found) = ranges
            .iter()
            .position(|range| line >= range.first && line <= range.last)
        {
            indexes[found].push(index);
        }
    }
    indexes
        .iter()
        .map(|found| {
            region_of_indexes(
                mappings,
                without_line_end_mark(mappings, found),
                generated_lines,
            )
        })
        .collect()
}

/// A script without a source map runs its lines as written.
pub fn whole_lines(generated_lines: &[String], range: LineRange) -> GeneratedRegion {
    GeneratedRegion {
        start_line: range.first as u32,
        start_column: 0,
        end_line: range.last as u32,
        end_column: generated_lines
            .get(range.last)
            .map_or(0, |line| line_length(line)),
    }
}

pub fn region_text(generated_lines: &[String], region: GeneratedRegion) -> String {
    let (start, end) = (region.start_line as usize, region.end_line as usize);
    let lines = generated_lines.get(start..=end.min(generated_lines.len().saturating_sub(1)));
    let lines = lines.unwrap_or_default();
    let last_index = lines.len().saturating_sub(1);
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let from = if index == 0 {
                byte_at_utf16(line, region.start_column)
            } else {
                0
            };
            let to = if index == last_index {
                byte_at_utf16(line, region.end_column)
            } else {
                line.len()
            };
            line.get(from..to.max(from)).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_codeless_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with("//")
}

/// A comma right before a closing bracket, spaces between allowed.
fn without_trailing_commas(code: &str) -> String {
    let characters: Vec<char> = code.chars().collect();
    characters
        .iter()
        .enumerate()
        .filter(|&(index, &character)| {
            let next = characters[index + 1..]
                .iter()
                .find(|next| !next.is_whitespace());
            character != ',' || !matches!(next, Some(')' | ']' | '}'))
        })
        .map(|(_, &character)| character)
        .collect()
}

/// Compilers drop blank and comment lines, add semicolons, drop trailing commas and swap quotes; none of that
/// changes what the code does.
fn normalized(code: &str) -> String {
    let joined = code
        .split('\n')
        .filter(|line| !is_codeless_line(line))
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\'', "\"")
        .replace(';', " ");
    without_trailing_commas(&joined)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Only code the compiler left as written can take an edit as written: renamed imports or lowered syntax can't.
pub fn is_verbatim(original_text: &str, generated_text: &str) -> bool {
    normalized(original_text) == normalized(generated_text)
}

/// A reload brings the sources back as built, so the edits its scripts were served with are written over them.
pub fn with_edited_lines(sources: &mut BTreeMap<String, Source>, edits: &[LineEdit]) {
    for edit in edits {
        let Some(source) = sources.get_mut(&edit.source_url) else {
            continue;
        };
        let mut lines = source.lines.to_vec();
        for (row, edited) in edit.edited_rows().into_iter().enumerate() {
            if let Some(line) = lines.get_mut(edit.first_line + row) {
                *line = edited.unwrap_or_default();
            }
        }
        source.lines = lines.into();
    }
}

/// Lines that differ from the script as built, saved or not.
pub fn edited_line_count(edits: &[LineEdit], source_url: &str) -> usize {
    edits
        .iter()
        .filter(|edit| edit.source_url == source_url)
        .map(|edit| {
            edit.edited_rows()
                .iter()
                .zip(&edit.compiled_lines)
                .filter(|(row, compiled)| row.as_deref() != Some(compiled.as_str()))
                .count()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(generated: (u32, u32), original_line: u32, original_column: u32) -> Mapping {
        Mapping {
            generated_line: generated.0,
            generated_column: generated.1,
            source_index: 0,
            original_line,
            original_column,
        }
    }

    fn lines() -> Vec<String> {
        [
            "function save(user) {",
            "  if (user.isAdmin) { audit(); }",
            "}",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn range(first: usize, last: usize) -> LineRange {
        LineRange { first, last }
    }

    fn strings(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    fn edit(first_line: usize, compiled: &[&str], text: &str) -> LineEdit {
        LineEdit {
            source_url: "app.ts".to_owned(),
            script_url: "app.js".to_owned(),
            first_line,
            compiled_lines: strings(compiled),
            saved_lines: compiled
                .iter()
                .map(|line| Some((*line).to_owned()))
                .collect(),
            text: text.to_owned(),
            region: whole_lines(&[], range(0, 0)),
            compiled: None,
        }
    }

    fn region(start: (u32, u32), end: (u32, u32)) -> GeneratedRegion {
        GeneratedRegion {
            start_line: start.0,
            start_column: start.1,
            end_line: end.0,
            end_column: end.1,
        }
    }

    #[test]
    fn spans_from_the_first_mapping_to_the_next_code_or_the_line_end() {
        let mappings = [
            at((0, 0), 4, 0),
            at((1, 2), 5, 0),
            at((1, 6), 5, 0),
            at((1, 22), 6, 0),
            at((2, 0), 7, 0),
        ];
        let lines = lines();
        assert_eq!(
            generated_regions(&mappings, 0, &[range(5, 5)], &lines),
            [Some(region((1, 2), (1, 22)))]
        );
        assert_eq!(
            generated_regions(&mappings, 0, &[range(5, 6)], &lines),
            [Some(region((1, 2), (1, 32)))]
        );
    }

    #[test]
    fn ignores_the_mapping_vite_adds_at_the_start_of_the_next_line() {
        let mappings = [
            at((1, 2), 5, 0),
            at((1, 6), 5, 4),
            at((2, 0), 5, 4),
            at((2, 0), 6, 0),
        ];
        assert_eq!(
            generated_regions(&mappings, 0, &[range(5, 5)], &lines()),
            [Some(region((1, 2), (1, 32)))]
        );
    }

    #[test]
    fn covers_several_generated_lines_for_a_block() {
        let mappings = [at((0, 0), 3, 0), at((1, 2), 4, 0), at((2, 0), 5, 0)];
        let lines = lines();
        let found = generated_regions(&mappings, 0, &[range(3, 5)], &lines)[0].unwrap();
        assert_eq!(region_text(&lines, found), lines.join("\n"));
    }

    #[test]
    fn finds_every_range_in_one_pass() {
        let mappings = [
            at((0, 0), 4, 0),
            at((1, 2), 5, 0),
            at((1, 22), 6, 0),
            at((2, 0), 7, 0),
        ];
        assert_eq!(
            generated_regions(
                &mappings,
                0,
                &[range(4, 4), range(7, 7), range(9, 9)],
                &lines()
            ),
            [
                Some(region((0, 0), (0, 21))),
                Some(region((2, 0), (2, 1))),
                None
            ]
        );
    }

    #[test]
    fn refuses_code_mixed_with_other_lines() {
        let mixed = [at((1, 2), 5, 0), at((1, 6), 6, 0), at((1, 9), 5, 0)];
        assert_eq!(
            generated_regions(&mixed, 0, &[range(5, 5)], &lines()),
            [None]
        );
        assert_eq!(
            generated_regions(&[at((1, 2), 5, 0)], 0, &[range(9, 9)], &lines()),
            [None]
        );
    }

    #[test]
    fn slices_columns_in_utf16_units() {
        let lines = strings(&["t('ação'); run();"]);
        assert_eq!(region_text(&lines, region((0, 11), (0, 17))), "run();");
    }

    #[test]
    fn ignores_spacing_semicolons_quotes_trailing_commas_and_comment_lines() {
        assert!(is_verbatim(
            "    if (user.isAdmin) {",
            "if (user.isAdmin)  {"
        ));
        assert!(is_verbatim("  this.save()", "this.save();"));
        assert!(is_verbatim(
            "run('a',)\n\n// why\nstop()",
            "run(\"a\");\nstop();"
        ));
    }

    #[test]
    fn refuses_code_the_compiler_changed() {
        assert!(!is_verbatim(
            "const total = sum(items);",
            "var total = sum(items);"
        ));
        assert!(!is_verbatim(
            "get(url)",
            "_http__WEBPACK_IMPORTED_MODULE_0__.get(url)"
        ));
    }

    #[test]
    fn keeps_the_line_count_when_lines_are_added_or_removed() {
        assert_eq!(
            edit(4, &["a", "b", "c"], "x").edited_rows(),
            [Some("x".to_owned()), None, None]
        );
        assert_eq!(
            edit(4, &["a", "b"], "x\ny\nz").edited_rows(),
            [Some("x".to_owned()), Some("y\nz".to_owned())]
        );
    }

    #[test]
    fn shows_each_edit_as_typed() {
        let edits = [edit(4, &["a", "b"], "x\ny\nz"), edit(9, &["c"], "w")];
        let lines = strings(&["0", "1", "2", "3", "x", "y\nz", "6"]);
        assert_eq!(
            range_text(&lines, &edits, "app.ts", range(3, 6)),
            "3\nx\ny\nz\n6"
        );
    }

    #[test]
    fn marks_only_the_lines_that_differ_from_the_disk() {
        let edits = [edit(4, &["a", "b"], "x\ny\nz")];
        assert!(is_line_changed(&edits, "app.ts", 4));
        assert!(!is_line_changed(
            &[edit(4, &["a", "b"], "a\nc")],
            "app.ts",
            4
        ));
    }

    #[test]
    fn replaces_the_edits_a_new_range_covers() {
        let mut saved = edit(4, &["a", "b"], "a\nb");
        saved.saved_lines = vec![Some("A".to_owned()), None];
        assert!(saved.has_changes());
        let edits = [saved, edit(9, &["c"], "w")];
        assert_eq!(
            saved_lines_of(&edits, "app.ts", range(3, 4), &strings(&["3", "a"])),
            [Some("3".to_owned()), Some("A".to_owned())]
        );
        let kept = without_overlapping(&edits, "app.ts", range(5, 6));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].first_line, 9);
        assert_eq!(range_label(range(4, 5)), "5–6");
        assert_eq!(range_label(range(4, 4)), "5");
    }

    #[test]
    fn writes_the_edits_over_reloaded_sources() {
        let source = Source {
            url: "app.ts".to_owned(),
            script_id: "1".to_owned(),
            source_index: Some(0),
            lines: strings(&["a", "b", "c", "d"]).into(),
        };
        let mut sources = BTreeMap::from([(source.url.clone(), source)]);
        with_edited_lines(&mut sources, &[edit(1, &["b", "c"], "B")]);
        assert_eq!(*sources["app.ts"].lines, ["a", "B", "", "d"]);
    }

    #[test]
    fn settles_an_edit_typed_back_as_built() {
        let changed = edit(1, &["b"], "B");
        assert!(!changed.is_settled());
        assert!(changed.typed_back().is_settled());
        assert_eq!(edited_line_count(&[changed], "app.ts"), 1);
    }
}
