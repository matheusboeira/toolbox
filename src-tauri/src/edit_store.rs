use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The debugger's edits kept between sessions: one file per page origin, whose JSON only the UI reads.
pub fn read(folder: &Path, origin: &str) -> io::Result<Option<String>> {
    match fs::read_to_string(file_of(folder, origin)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// `None` forgets the origin's edits.
pub fn write(folder: &Path, origin: &str, text: Option<&str>) -> io::Result<()> {
    let path = file_of(folder, origin);

    let Some(text) = text else {
        return match fs::remove_file(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    };
    fs::create_dir_all(folder)?;
    write_whole(&path, text.as_bytes())
}

/// A large piece of the kept edits (a built script, its map), written once and named by the UI.
pub fn read_part(folder: &Path, name: &str) -> io::Result<Vec<u8>> {
    fs::read(part_of(folder, name))
}

pub fn write_part(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let path = part_of(folder, name);

    fs::create_dir_all(path.parent().unwrap_or(folder))?;
    write_whole(&path, bytes)
}

/// Written beside and renamed over, so a crash mid-write leaves the old file whole instead of a truncated one.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let written = path.with_extension("tmp");
    fs::write(&written, bytes)?;
    fs::rename(written, path)
}

pub fn remove_part(folder: &Path, name: &str) -> io::Result<()> {
    match fs::remove_file(part_of(folder, name)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Only letters and digits reach the file name, so an origin can't name a path outside the folder.
fn safe_name(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn file_of(folder: &Path, origin: &str) -> PathBuf {
    folder.join(format!("{}.json", safe_name(origin)))
}

fn part_of(folder: &Path, name: &str) -> PathBuf {
    folder.join("parts").join(safe_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_forgets_an_origin() {
        let folder = tempfile::tempdir().unwrap();
        let edits = folder.path().join("edits");

        assert_eq!(read(&edits, "http://localhost:9090").unwrap(), None);
        write(&edits, "http://localhost:9090", Some("{}")).unwrap();
        assert_eq!(
            read(&edits, "http://localhost:9090").unwrap().as_deref(),
            Some("{}")
        );
        write(&edits, "http://localhost:9090", None).unwrap();
        write(&edits, "http://localhost:9090", None).unwrap();
        assert_eq!(read(&edits, "http://localhost:9090").unwrap(), None);
    }

    #[test]
    fn stays_inside_the_folder() {
        let folder = Path::new("edits");

        assert_eq!(file_of(folder, "../../x"), folder.join("______x.json"));
        assert_eq!(part_of(folder, "../x"), folder.join("parts").join("___x"));
    }

    #[test]
    fn keeps_and_removes_a_part() {
        let folder = tempfile::tempdir().unwrap();
        let edits = folder.path().join("edits");

        assert!(read_part(&edits, "a1-script").is_err());
        write_part(&edits, "a1-script", "olá".as_bytes()).unwrap();
        assert_eq!(read_part(&edits, "a1-script").unwrap(), "olá".as_bytes());
        remove_part(&edits, "a1-script").unwrap();
        remove_part(&edits, "a1-script").unwrap();
        assert!(read_part(&edits, "a1-script").is_err());
    }
}
