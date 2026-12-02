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

    if bytes.contains(&0) {
        return Ok(Preview::Binary);
    }

    let text = String::from_utf8_lossy(&bytes);
    let lines = text.lines().map(str::to_owned).collect();

    Ok(Preview::Text {
        lines,
        is_truncated: length > MAX_PREVIEW_BYTES,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
