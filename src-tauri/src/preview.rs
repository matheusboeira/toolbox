use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Serialize;

const MAX_PREVIEW_BYTES: u64 = 512 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Preview {
    Text {
        lines: Vec<String>,
        is_truncated: bool,
    },
    Binary,
}

pub fn read_preview(path: &Path) -> std::io::Result<Preview> {
    let mut bytes = Vec::new();
    let length = File::open(path)?.metadata()?.len();

    File::open(path)?
        .take(MAX_PREVIEW_BYTES)
        .read_to_end(&mut bytes)?;

    let text = match utf16_text(&bytes) {
        Some(text) => text,
        None if bytes.contains(&0) => return Ok(Preview::Binary),
        None => String::from_utf8_lossy(&bytes).into_owned(),
    };
    let lines = text.lines().map(str::to_owned).collect();

    Ok(Preview::Text {
        lines,
        is_truncated: length > MAX_PREVIEW_BYTES,
    })
}

/// Text that starts with a UTF-16 byte order mark, as Windows tools often write it; its zero bytes are not binary.
fn utf16_text(bytes: &[u8]) -> Option<String> {
    let (rest, is_little_endian) = match bytes {
        [0xFF, 0xFE, rest @ ..] => (rest, true),
        [0xFE, 0xFF, rest @ ..] => (rest, false),
        _ => return None,
    };
    let units = rest.as_chunks::<2>().0.iter().map(|&pair| {
        if is_little_endian {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    });
    Some(
        char::decode_utf16(units)
            .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_utf16_text_with_a_byte_order_mark() {
        let folder = tempfile::tempdir().unwrap();
        let text = folder.path().join("a.txt");
        let bytes: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("ação\r\nb".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        std::fs::write(&text, bytes).unwrap();

        assert!(matches!(
            read_preview(&text).unwrap(),
            Preview::Text { lines, .. } if lines == ["ação", "b"]
        ));
    }

    #[test]
    fn shows_text_by_line_and_refuses_binaries() {
        let folder = tempfile::tempdir().unwrap();
        let text = folder.path().join("a.ts");
        let binary = folder.path().join("a.exe");

        std::fs::write(&text, "one\r\ntwo\n").unwrap();
        std::fs::write(&binary, b"MZ\x00\x00").unwrap();

        assert!(matches!(
            read_preview(&text).unwrap(),
            Preview::Text { lines, is_truncated: false } if lines == ["one", "two"]
        ));
        assert!(matches!(read_preview(&binary).unwrap(), Preview::Binary));
    }
}
