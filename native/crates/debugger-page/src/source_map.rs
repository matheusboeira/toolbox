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
    let (mut source, mut original_line) = (0_i64, 0_i64);
    for (generated_line, line) in mappings.split(';').enumerate() {
        let mut generated_column = 0_i64;
        for values in line.split(',').map(decode_segment) {
            let [column, source_step, line_step] =
                [0, 1, 2].map(|index| values.get(index).copied().unwrap_or_default());
            generated_column += column;
            if values.len() < 2 {
                continue;
            }
            source += source_step;
            original_line += line_step;
            decoded.push(Mapping {
                generated_line: generated_line as u32,
                generated_column: generated_column.max(0) as u32,
                source_index: source.max(0) as usize,
                original_line: original_line.max(0) as u32,
            });
        }
    }
    decoded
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
pub fn parse_source_map(text: &str) -> Option<RawSourceMap> {
    serde_json::from_str(text).ok()
}

/// Inline maps arrive as base64 `data:` URLs, whose bytes are UTF-8.
pub fn inline_source_map(url: &str) -> Option<String> {
    let rest = url.strip_prefix(INLINE_PREFIX)?;
    let (_, encoded) = rest.split_once(BASE64_MARK)?;
    String::from_utf8(decode_base64(encoded)?).ok()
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

    fn mapping(generated: (u32, u32), original_line: u32) -> Mapping {
        Mapping {
            generated_line: generated.0,
            generated_column: generated.1,
            source_index: 0,
            original_line,
        }
    }

    #[test]
    fn turns_relative_vlq_segments_into_absolute_positions() {
        assert_eq!(
            decode_mappings(MAPPINGS),
            vec![mapping((0, 0), 0), mapping((0, 4), 1), mapping((2, 2), 3)]
        );
        assert_eq!(
            decode_mappings("gBAAgB,CAAD"),
            vec![mapping((0, 16), 0), mapping((0, 17), 0)]
        );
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
            Some(mapping((0, 4), 1))
        );
        assert_eq!(
            generated_position(&mappings, 0, 2),
            Some(mapping((2, 2), 3))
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
