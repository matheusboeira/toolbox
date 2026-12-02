use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// `line` counts from 0; `expected` is the text the line must still have on disk.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineChange {
    pub line: usize,
    pub expected: String,
    pub text: String,
}

/// Writes every change into the project file, or none when one line no longer matches.
pub fn save_lines(root: &Path, relative: &str, changes: &[LineChange]) -> Result<PathBuf, String> {
    let path = project_file(root, relative)?;
    let content = fs::read_to_string(&path).map_err(|_| "read-failed".to_owned())?;
    let updated = with_changes(&content, changes)?;

    fs::write(&path, updated).map_err(|_| "write-failed".to_owned())?;
    Ok(path)
}

/// A path the page names stays inside the project folder, whatever `..` it holds.
fn project_file(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let outside = || "source-not-in-project".to_owned();
    let root = root
        .canonicalize()
        .map_err(|_| "path-not-found".to_owned())?;
    let path = root.join(relative).canonicalize().map_err(|_| outside())?;

    if Path::new(relative).is_absolute() || !path.starts_with(&root) || !path.is_file() {
        return Err(outside());
    }
    Ok(path)
}

fn with_changes(content: &str, changes: &[LineChange]) -> Result<String, String> {
    let ending = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = content
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();

    for change in changes {
        let current = lines
            .get_mut(change.line)
            .ok_or_else(|| "line-changed".to_owned())?;

        if *current != change.expected {
            return Err("line-changed".to_owned());
        }
        *current = &change.text;
    }
    Ok(lines.join(ending))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(line: usize, expected: &str, text: &str) -> LineChange {
        LineChange {
            line,
            expected: expected.to_owned(),
            text: text.to_owned(),
        }
    }

    fn project(content: &str) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("src")).unwrap();
        fs::write(folder.path().join("src").join("app.ts"), content).unwrap();
        folder
    }

    #[test]
    fn writes_the_lines_and_keeps_the_line_endings() {
        let folder = project("if (a) {\r\n  run()\r\n}\r\n");

        let path = save_lines(
            folder.path(),
            "src/app.ts",
            &[change(0, "if (a) {", "if (!a) {")],
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "if (!a) {\r\n  run()\r\n}\r\n"
        );
    }

    #[test]
    fn writes_nothing_when_a_line_changed_on_disk() {
        let folder = project("one\ntwo\n");
        let changes = [change(0, "one", "1"), change(1, "deux", "2")];

        assert_eq!(
            save_lines(folder.path(), "src/app.ts", &changes).unwrap_err(),
            "line-changed"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("src/app.ts")).unwrap(),
            "one\ntwo\n"
        );
    }

    #[test]
    fn refuses_files_outside_the_project() {
        let folder = project("one\n");
        let project_root = folder.path().join("src");

        assert_eq!(
            save_lines(&project_root, "../src/app.ts", &[]).map(|_| ()),
            Ok(())
        );
        assert_eq!(
            save_lines(&project_root, "../../outside.ts", &[]).unwrap_err(),
            "source-not-in-project"
        );
        fs::write(folder.path().join("secret.txt"), "x").unwrap();
        assert_eq!(
            save_lines(&project_root, "../secret.txt", &[]).unwrap_err(),
            "source-not-in-project"
        );
    }
}
