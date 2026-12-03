use std::fs;
use std::io;
use std::path::Path;

/// Exported rules and network logs stay far below this; a larger file is not one of them.
pub const MAX_TEXT_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// A file over `MAX_TEXT_FILE_BYTES` or not UTF-8 reads as an error.
pub fn read(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.len() > MAX_TEXT_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file too large"));
    }
    fs::read_to_string(path)
}

pub fn write(path: &Path, text: &str) -> io::Result<()> {
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("rules.json");

        write(&path, "{\"rules\": []}").unwrap();

        assert_eq!(read(&path).unwrap(), "{\"rules\": []}");
    }

    #[test]
    fn refuses_a_file_that_is_not_text() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("image.png");
        fs::write(&path, [0xff, 0xfe, 0x00, 0x9f]).unwrap();

        assert!(read(&path).is_err());
    }
}
