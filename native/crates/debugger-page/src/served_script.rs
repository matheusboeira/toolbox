use crate::{
    line_edit::{CompiledFunction, GeneratedRegion, LineEdit, region_text},
    mock_rules::base64_of,
    source_map::{Mapping, byte_at_utf16, decode_base64, encode_mappings, utf16_length},
};

const INLINE_MAP_STARTS: [&str; 2] = ["//# sourceMappingURL=", "//@ sourceMappingURL="];
const INLINE_MAP_TYPE: &str = "data:application/json;";
const INLINE_MAP_CHARSET: &str = "charset=utf-8;";
const INLINE_MAP_ENCODING: &str = "base64,";
const MAPPINGS_KEY: &str = "\"mappings\"";

pub struct ServedScript {
    pub text: String,
    pub mappings: String,
}

fn indentation_of(line: &str) -> u32 {
    utf16_length(&line[..line.len() - line.trim_start().len()])
}

fn line_count(region: GeneratedRegion) -> usize {
    (region.end_line - region.start_line + 1) as usize
}

/// The region's code as served: the edited function compiled, or the edit as typed with the compiler's semicolon
/// kept, padded with blank lines to the region's line count when shorter.
fn served_lines(lines: &[String], edit: &LineEdit) -> Vec<String> {
    let region = edit.region;
    let mut inserted: Vec<String> = match &edit.compiled {
        Some(compiled) => compiled.code.split('\n').map(str::to_owned).collect(),
        None => typed_lines(lines, region, &edit.text),
    };
    let count = line_count(region).max(inserted.len());
    inserted.resize(count, String::new());
    inserted
}

fn typed_lines(lines: &[String], region: GeneratedRegion, text: &str) -> Vec<String> {
    let current = region_text(lines, region);
    let needs_semicolon = current.trim_end().ends_with(';') && !text.trim_end().ends_with(';');
    let semicolon = if needs_semicolon { ";" } else { "" };
    format!("{}{semicolon}", text.trim())
        .split('\n')
        .map(str::to_owned)
        .collect()
}

fn is_inside(mapping: &Mapping, region: GeneratedRegion) -> bool {
    let position = (mapping.generated_line, mapping.generated_column);
    position >= (region.start_line, region.start_column)
        && position < (region.end_line, region.end_column)
}

/// Code after the region moves with it: down by the lines the edit added, and along its last line by the change in
/// that line's length.
fn moved_after(mapping: Mapping, region: GeneratedRegion, served: &[String]) -> Mapping {
    let is_on_end_line = mapping.generated_line == region.end_line;
    let is_after = mapping.generated_line > region.end_line
        || (is_on_end_line && mapping.generated_column >= region.end_column);
    if !is_after {
        return mapping;
    }
    let added_lines = served.len() as u32 - (region.end_line - region.start_line + 1);
    let start = if served.len() == 1 {
        region.start_column
    } else {
        0
    };
    let after_column = start + served.last().map_or(0, |line| utf16_length(line));
    Mapping {
        generated_line: mapping.generated_line + added_lines,
        generated_column: if is_on_end_line {
            mapping.generated_column + after_column - region.end_column
        } else {
            mapping.generated_column
        },
        ..mapping
    }
}

/// Each served line of the edit maps to its row of the original, as the code view lays the edit over it: added
/// lines go to the last row.
fn edited_mappings(mappings: &[Mapping], edit: &LineEdit, served: &[String]) -> Vec<Mapping> {
    let region = edit.region;
    let source_index = mappings
        .iter()
        .find(|mapping| is_inside(mapping, region))
        .map(|mapping| mapping.source_index);
    let typed_lines: Vec<&str> = edit.text.split('\n').collect();
    let leading = &edit.text[..edit.text.len() - edit.text.trim_start().len()];
    let trimmed_rows = leading.matches('\n').count();
    let moved = mappings
        .iter()
        .filter(|mapping| !is_inside(mapping, region))
        .map(|&mapping| moved_after(mapping, region, served));
    if let (Some(compiled), Some(source_index)) = (&edit.compiled, source_index) {
        return moved
            .chain(compiled_mappings(compiled, edit, source_index))
            .collect();
    }
    let added = served.iter().enumerate().filter_map(|(index, line)| {
        let source_index = source_index.filter(|_| !line.trim().is_empty())?;
        let row = index + trimmed_rows;
        Some(Mapping {
            generated_line: region.start_line + index as u32,
            generated_column: if index == 0 {
                region.start_column
            } else {
                indentation_of(line)
            },
            source_index,
            original_line: (edit.first_line + row.min(edit.compiled_lines.len() - 1)) as u32,
            original_column: typed_lines
                .get(row)
                .map_or(0, |typed| indentation_of(typed)),
        })
    });
    moved.chain(added).collect()
}

/// Lines the edit added map to its last row, as the code view lays the edit over the original lines.
fn compiled_mappings(
    compiled: &CompiledFunction,
    edit: &LineEdit,
    source_index: usize,
) -> impl Iterator<Item = Mapping> {
    let region = edit.region;
    let last_row = edit.compiled_lines.len() - 1;
    let first_line = edit.first_line;
    compiled.mappings.iter().map(move |mapping| {
        let row = (mapping.original_line as usize).saturating_sub(first_line);
        Mapping {
            generated_line: region.start_line + mapping.line,
            generated_column: if mapping.line == 0 {
                region.start_column + mapping.column
            } else {
                mapping.column
            },
            source_index,
            original_line: (first_line + row.min(last_row)) as u32,
            original_column: mapping.original_column,
        }
    })
}

fn replace_region(lines: &mut Vec<String>, region: GeneratedRegion, served: &[String]) {
    let (start, end) = (region.start_line as usize, region.end_line as usize);
    let first = lines.get(start).map_or("", String::as_str);
    let before = first[..byte_at_utf16(first, region.start_column)].to_owned();
    let last = lines.get(end).map_or("", String::as_str);
    let after = last[byte_at_utf16(last, region.end_column)..].to_owned();
    let last_index = served.len() - 1;
    let replaced: Vec<String> = served
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let prefix = if index == 0 { before.as_str() } else { "" };
            let suffix = if index == last_index {
                after.as_str()
            } else {
                ""
            };
            format!("{prefix}{line}{suffix}")
        })
        .collect();
    lines.splice(start..=end.min(lines.len().saturating_sub(1)), replaced);
}

/// Where the value of the map's `mappings` key sits. Only a key can hold `"mappings"` between bare quotes: inside a
/// JSON string they are escaped. Found as text, since parsing a large bundle's map, with every source in it, costs
/// more memory than it needs.
fn mappings_value(map_text: &str) -> Option<(usize, usize)> {
    map_text.match_indices(MAPPINGS_KEY).find_map(|(index, _)| {
        let rest = &map_text[index + MAPPINGS_KEY.len()..];
        let after_colon = rest.trim_start().strip_prefix(':')?.trim_start();
        let value = after_colon.strip_prefix('"')?;
        let start = map_text.len() - value.len();
        Some((start, start + value.find('"')?))
    })
}

pub fn map_with_mappings(map_text: &str, mappings: &str) -> String {
    match mappings_value(map_text) {
        Some((start, end)) => format!("{}{mappings}{}", &map_text[..start], &map_text[end..]),
        None => map_text.to_owned(),
    }
}

fn is_base64_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
}

/// Where the base64 of a source map inline in the script sits.
fn inline_map(text: &str) -> Option<(usize, usize)> {
    INLINE_MAP_STARTS
        .iter()
        .flat_map(|start| text.match_indices(start))
        .filter_map(|(index, start)| {
            let rest = text[index + start.len()..].strip_prefix(INLINE_MAP_TYPE)?;
            let rest = rest.strip_prefix(INLINE_MAP_CHARSET).unwrap_or(rest);
            let encoded = rest.strip_prefix(INLINE_MAP_ENCODING)?;
            let length = encoded
                .bytes()
                .take_while(|&byte| is_base64_byte(byte))
                .count();
            let start = text.len() - encoded.len();
            (length > 0).then_some((start, start + length))
        })
        .min()
}

fn with_inline_mappings(text: String, mappings: &str) -> String {
    let Some((start, end)) = inline_map(&text) else {
        return text;
    };
    let Some(map_text) =
        decode_base64(&text[start..end]).and_then(|bytes| String::from_utf8(bytes).ok())
    else {
        return text;
    };
    let encoded = base64_of(&map_with_mappings(&map_text, mappings));
    format!("{}{encoded}{}", &text[..start], &text[end..])
}

/// The script as built with every edit of it in place, and its mappings moved along; a map inline in the script is
/// rewritten here, an external one takes `mappings`.
pub fn served_script(
    built_lines: &[String],
    built_mappings: &[Mapping],
    edits: &[LineEdit],
) -> ServedScript {
    let mut lines = built_lines.to_vec();
    let mut bottom_up: Vec<&LineEdit> = edits.iter().collect();
    bottom_up
        .sort_by_key(|edit| std::cmp::Reverse((edit.region.start_line, edit.region.start_column)));
    let mut mappings = built_mappings.to_vec();
    for edit in bottom_up.into_iter().filter(|edit| !edit.is_as_built()) {
        let served = served_lines(&lines, edit);
        mappings = edited_mappings(&mappings, edit, &served);
        replace_region(&mut lines, edit.region, &served);
    }
    let encoded = encode_mappings(&mappings);
    ServedScript {
        text: with_inline_mappings(lines.join("\n"), &encoded),
        mappings: encoded,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::source_map::decode_mappings;

    fn at(generated: (u32, u32), original_line: u32, original_column: u32) -> Mapping {
        Mapping {
            generated_line: generated.0,
            generated_column: generated.1,
            source_index: 0,
            original_line,
            original_column,
        }
    }

    fn edit(lines: (u32, u32), end_column: u32, text: &str) -> LineEdit {
        LineEdit {
            source_url: "app.ts".to_owned(),
            script_url: "app.js".to_owned(),
            first_line: lines.0 as usize,
            compiled_lines: vec![String::new(); (lines.1 - lines.0 + 1) as usize],
            saved_lines: Vec::new(),
            text: text.to_owned(),
            region: GeneratedRegion {
                start_line: lines.0,
                start_column: 2,
                end_line: lines.1,
                end_column,
            },
            compiled: None,
        }
    }

    fn built() -> Vec<String> {
        ["run(() => {", "  a();", "  b();", "});"]
            .map(str::to_owned)
            .to_vec()
    }

    fn mappings() -> Vec<Mapping> {
        vec![
            at((0, 0), 0, 0),
            at((1, 2), 1, 2),
            at((2, 2), 2, 2),
            at((3, 0), 3, 0),
        ]
    }

    #[test]
    fn puts_an_edit_in_place_and_keeps_the_semicolon_the_compiler_added() {
        let served = served_script(&built(), &mappings(), &[edit((1, 1), 6, "c()")]);
        assert_eq!(served.text, "run(() => {\n  c();\n  b();\n});");
    }

    #[test]
    fn keeps_the_line_count_of_a_shorter_edit() {
        let served = served_script(&built(), &mappings(), &[edit((1, 2), 6, "c()")]);
        assert_eq!(served.text, "run(() => {\n  c();\n\n});");
    }

    #[test]
    fn maps_every_added_line_to_the_edited_line_and_moves_the_code_below() {
        let longer = served_script(
            &built(),
            &mappings(),
            &[edit((1, 1), 6, "if (x) {\n    c()\n  }")],
        );
        assert_eq!(longer.text.split('\n').count(), 6);
        assert_eq!(
            decode_mappings(&longer.mappings),
            [
                at((0, 0), 0, 0),
                at((1, 2), 1, 0),
                at((2, 4), 1, 4),
                at((3, 2), 1, 2),
                at((4, 2), 2, 2),
                at((5, 0), 3, 0),
            ]
        );
    }

    #[test]
    fn rewrites_an_inline_source_map() {
        let map = base64_of(&json!({ "mappings": encode_mappings(&mappings()) }).to_string());
        let mut lines = built();
        lines.push(format!(
            "//# sourceMappingURL=data:application/json;base64,{map}"
        ));
        let served = served_script(&lines, &mappings(), &[edit((1, 1), 6, "c()\nd()")]);
        let served_map = served.text.split("base64,").nth(1).unwrap();
        let decoded: Value = serde_json::from_slice(&decode_base64(served_map).unwrap()).unwrap();
        assert_eq!(decoded, json!({ "mappings": served.mappings }));
    }

    #[test]
    fn swaps_the_mappings_key_only_never_text_inside_a_source() {
        let map = json!({ "sourcesContent": ["const x = {\"mappings\": \"no\"}"], "mappings": "AAAA", "names": [] });
        let swapped: Value =
            serde_json::from_str(&map_with_mappings(&map.to_string(), "CCCC")).unwrap();
        assert_eq!(
            swapped,
            json!({ "sourcesContent": ["const x = {\"mappings\": \"no\"}"], "mappings": "CCCC", "names": [] })
        );
    }
}
