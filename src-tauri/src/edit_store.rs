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
    fs::write(path, text)
}

/// Only letters and digits reach the file name, so an origin can't name a path outside the folder.
fn file_of(folder: &Path, origin: &str) -> PathBuf {
    let name: String = origin
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect();

    folder.join(format!("{name}.json"))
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
    }
}
