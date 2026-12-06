use serde::Deserialize;

const BASE64_DIGITS: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const VLQ_SHIFT: u32 = 5;
const VLQ_CONTINUATION: i64 = 1 << VLQ_SHIFT;
const VLQ_DIGIT_MASK: i64 = VLQ_CONTINUATION - 1;
const BASE64_BITS: u32 = 6;
const BYTE_BITS: u32 = 8;
const INLINE_PREFIX: &str = "data:application/json";
const BASE64_MARK: &str = ";base64,";

/// Lines and columns count from 0, as in the source map format and the Chrome DevTools Protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub generated_line: u32,
    pub generated_column: u32,
    pub source_index: usize,
    pub original_line: u32,
    pub original_column: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSourceMap {
    pub sources: Vec<String>,
    #[serde(default)]
    pub sources_content: Vec<Option<String>>,
    pub source_root: Option<String>,
    pub mappings: String,
}

fn digit_of(byte: u8) -> Option<i64> {
    BASE64_DIGITS
        .iter()
        .position(|&digit| digit == byte)
        .map(|index| index as i64)
}

fn decode_segment(segment: &str) -> Vec<i64> {
    let mut values = Vec::new();
    let (mut value, mut shift) = (0_i64, 0_u32);
    for digit in segment.bytes().filter_map(digit_of) {
        value += (digit & VLQ_DIGIT_MASK) << shift;
        shift += VLQ_SHIFT;
        if digit & VLQ_CONTINUATION == 0 {
            values.push(if value & 1 == 1 {
                -(value >> 1)
            } else {
                value >> 1
            });
            (value, shift) = (0, 0);
        }
    }
    values
}

/// Every field but the generated column is relative to the previous segment, across lines.
pub fn decode_mappings(mappings: &str) -> Vec<Mapping> {
    let mut decoded = Vec::new();
    let (mut source, mut original_line, mut original_column) = (0_i64, 0_i64, 0_i64);
    for (generated_line, line) in mappings.split(';').enumerate() {
        let mut generated_column = 0_i64;
        for values in line.split(',').map(decode_segment) {
            let [column, source_step, line_step, column_step] =
                [0, 1, 2, 3].map(|index| values.get(index).copied().unwrap_or_default());
            generated_column += column;
            if values.len() < 2 {
                continue;
            }
            source += source_step;
            original_line += line_step;
            original_column += column_step;
            decoded.push(Mapping {
                generated_line: generated_line as u32,
                generated_column: generated_column.max(0) as u32,
                source_index: source.max(0) as usize,
                original_line: original_line.max(0) as u32,
                original_column: original_column.max(0) as u32,
            });
        }
    }
    decoded
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
fn encode_value(value: i64) -> String {
    let mut rest = if value < 0 {
        (-value << 1) | 1
    } else {
        value << 1
    };
    let mut encoded = String::new();
    loop {
        let digit = rest & VLQ_DIGIT_MASK;
        rest >>= VLQ_SHIFT;
        let digit = if rest > 0 {
            digit | VLQ_CONTINUATION
        } else {
            digit
        };
        encoded.push(BASE64_DIGITS[digit as usize] as char);
        if rest == 0 {
            return encoded;
        }
    }
}

/// The reverse of `decode_mappings`, sorted by generated position first.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
pub fn encode_mappings(mappings: &[Mapping]) -> String {
    let mut sorted = mappings.to_vec();
    sorted.sort_by_key(|mapping| (mapping.generated_line, mapping.generated_column));
    let mut encoded = String::new();
    let mut last = Mapping {
        generated_line: 0,
        generated_column: 0,
        source_index: 0,
        original_line: 0,
        original_column: 0,
    };
    for (index, mapping) in sorted.iter().enumerate() {
        let is_same_line = mapping.generated_line == last.generated_line;
        if is_same_line && index > 0 {
            encoded.push(',');
        }
        if !is_same_line {
            encoded.push_str(&";".repeat((mapping.generated_line - last.generated_line) as usize));
        }
        let column_start = if is_same_line {
            last.generated_column
        } else {
            0
        };
        let steps = [
            i64::from(mapping.generated_column) - i64::from(column_start),
            mapping.source_index as i64 - last.source_index as i64,
            i64::from(mapping.original_line) - i64::from(last.original_line),
            i64::from(mapping.original_column) - i64::from(last.original_column),
        ];
        encoded.extend(steps.map(encode_value));
        last = *mapping;
    }
    encoded
}

/// The mapping the generated position falls in: the last one starting at or before it on its line.
pub fn original_position(mappings: &[Mapping], line: u32, column: u32) -> Option<Mapping> {
    let on_line = || {
        mappings
            .iter()
            .filter(|mapping| mapping.generated_line == line)
    };
    on_line()
        .rfind(|mapping| mapping.generated_column <= column)
        .or_else(|| on_line().next())
        .copied()
}

/// Where a breakpoint on an original line lands: that line's first generated code, or the next line that has any.
pub fn generated_position(
    mappings: &[Mapping],
    source_index: usize,
    original_line: u32,
) -> Option<Mapping> {
    mappings
        .iter()
        .filter(|mapping| {
            mapping.source_index == source_index && mapping.original_line >= original_line
        })
        .min_by_key(|mapping| {
            (
                mapping.original_line,
                mapping.generated_line,
                mapping.generated_column,
            )
        })
        .copied()
}

/// shortcut: no index maps (`sections`), which Vite and the Angular CLI do not emit, add them if a bundler needs it.
/// The byte where the `utf16`th UTF-16 unit starts: source maps and the folder search count columns in UTF-16, as
/// JavaScript does.
pub fn byte_at_utf16(text: &str, utf16: u32) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= utf16 as usize {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
pub fn utf16_length(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

pub fn parse_source_map(text: &str) -> Option<RawSourceMap> {
    serde_json::from_str(text).ok()
}

/// Inline maps arrive as base64 `data:` URLs, whose bytes are UTF-8.
pub fn inline_source_map(url: &str) -> Option<String> {
    let rest = url.strip_prefix(INLINE_PREFIX)?;
    let (_, encoded) = rest.split_once(BASE64_MARK)?;
    String::from_utf8(decode_base64(encoded)?).ok()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the line edits UI wires it in, next")
)]
pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let buffer = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |buffer, (index, &byte)| {
                buffer | u32::from(byte) << (16 - 8 * index)
            });
        for digit in 0..4 {
            let is_padding = digit > chunk.len();
            let value = (buffer >> (18 - 6 * digit)) & 0x3f;
            encoded.push(if is_padding {
                '='
            } else {
                BASE64_DIGITS[value as usize] as char
            });
        }
    }
    encoded
}

pub(crate) fn decode_base64(encoded: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(encoded.len() * 3 / 4);
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for byte in encoded.bytes().filter(|&byte| byte != b'=') {
        buffer = (buffer << BASE64_BITS) | digit_of(byte)? as u32;
        bits += BASE64_BITS;
        if bits >= BYTE_BITS {
            bits -= BYTE_BITS;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Line 0: column 0 maps to source 0 at 0:0, column 4 to 1:2. Line 1 is empty. Line 2: column 2 maps to 3:0.
    const MAPPINGS: &str = "AAAA,IACE;;EAEF";

    fn mapping(generated: (u32, u32), original: (u32, u32)) -> Mapping {
        Mapping {
            generated_line: generated.0,
            generated_column: generated.1,
            source_index: 0,
            original_line: original.0,
            original_column: original.1,
        }
    }

    #[test]
    fn turns_relative_vlq_segments_into_absolute_positions() {
        assert_eq!(
            decode_mappings(MAPPINGS),
            vec![
                mapping((0, 0), (0, 0)),
                mapping((0, 4), (1, 2)),
                mapping((2, 2), (3, 0))
            ]
        );
        assert_eq!(
            decode_mappings("gBAAgB,CAAD"),
            vec![mapping((0, 16), (0, 16)), mapping((0, 17), (0, 15))]
        );
    }

    #[test]
    fn encodes_mappings_back_as_they_were_read() {
        assert_eq!(encode_mappings(&decode_mappings(MAPPINGS)), MAPPINGS);
        assert_eq!(
            encode_mappings(&decode_mappings("gBAAgB,CAAD")),
            "gBAAgB,CAAD"
        );
    }

    #[test]
    fn encodes_base64_with_padding() {
        for text in ["", "a", "ab", "abc", "ação = 1;"] {
            let encoded = encode_base64(text.as_bytes());
            assert_eq!(decode_base64(&encoded).unwrap(), text.as_bytes());
        }
        assert_eq!(encode_base64(b"ab"), "YWI=");
    }

    #[test]
    fn finds_original_lines_and_breakpoint_places() {
        let mappings = decode_mappings(MAPPINGS);

        assert_eq!(
            original_position(&mappings, 0, 6).map(|found| found.original_line),
            Some(1)
        );
        assert_eq!(
            original_position(&mappings, 2, 0).map(|found| found.original_line),
            Some(3)
        );
        assert_eq!(original_position(&mappings, 1, 0), None);
        assert_eq!(
            generated_position(&mappings, 0, 1),
            Some(mapping((0, 4), (1, 2)))
        );
        assert_eq!(
            generated_position(&mappings, 0, 2),
            Some(mapping((2, 2), (3, 0)))
        );
        assert_eq!(generated_position(&mappings, 0, 4), None);
    }

    #[test]
    fn decodes_an_inline_utf8_map() {
        let url = "data:application/json;charset=utf-8;base64,eyJzb3VyY2VzIjpbImHDp8Ojby50cyJdLCJtYXBwaW5ncyI6IiJ9";

        let map = inline_source_map(url).and_then(|text| parse_source_map(&text));

        assert_eq!(map.map(|map| map.sources), Some(vec!["ação.ts".to_owned()]));
        assert_eq!(inline_source_map("app.js.map"), None);
    }
}
