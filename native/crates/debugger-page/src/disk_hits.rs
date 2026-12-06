use std::collections::HashSet;

use toolbox_core::search::{FoundFile, LineHit};

use crate::{
    project_folder::{ProjectFolder, disk_url, relative_to},
    source_search::{SourceHit, SourceHits},
};

/// The byte where the `utf16`th UTF-16 unit starts: the folder search counts in UTF-16, as JavaScript does.
fn byte_offset(text: &str, utf16: u32) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= utf16 as usize {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

/// The folder search counts lines from 1 and keeps the indentation, the code view counts from 0 without it.
fn hit_on_disk(hit: &LineHit) -> SourceHit {
    let trimmed = hit.text.trim_start();
    let indent = hit.text.len() - trimmed.len();
    let byte = |utf16: u32| byte_offset(&hit.text, utf16).saturating_sub(indent);
    SourceHit {
        line: hit.line.saturating_sub(1) as u32,
        text: trimmed.to_owned(),
        ranges: hit
            .ranges
            .iter()
            .map(|&[start, end]| (byte(start), byte(end)))
            .collect(),
    }
}

/// The folder's files the page has not loaded, since the browser already searched the ones it has.
pub fn disk_hits(
    found: &[FoundFile],
    project: &ProjectFolder,
    loaded_paths: &HashSet<String>,
    is_in_scope: impl Fn(&str) -> bool,
) -> Vec<SourceHits> {
    found
        .iter()
        .filter_map(|file| {
            let relative = relative_to(&project.folder, &file.path)?;
            let url = disk_url(&project.origin, &relative);
            let is_shown = !loaded_paths.contains(&relative) && is_in_scope(&url);
            is_shown.then(|| SourceHits {
                url,
                hits: file.hits.iter().map(hit_on_disk).collect(),
                is_on_disk: true,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> ProjectFolder {
        ProjectFolder {
            origin: "http://localhost:5173".to_owned(),
            folder: r"C:\Projects\app".to_owned(),
            is_editable: true,
        }
    }

    fn found(path: &str, text: &str, range: [u32; 2]) -> FoundFile {
        FoundFile {
            path: path.to_owned(),
            name: String::new(),
            size: 0,
            modified_ms: 0,
            hits: vec![LineHit {
                line: 3,
                text: text.to_owned(),
                ranges: vec![range],
            }],
        }
    }

    #[test]
    fn turns_a_folder_hit_into_a_code_view_hit() {
        let files = [found(
            r"C:\Projects\app\src\lazy page.tsx",
            "  const ação = token;",
            [15, 20],
        )];
        let hits = disk_hits(&files, &project(), &HashSet::new(), |_| true);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "http://localhost:5173/src/lazy%20page.tsx");
        assert!(hits[0].is_on_disk);
        let hit = &hits[0].hits[0];
        assert_eq!((hit.line, hit.text.as_str()), (2, "const ação = token;"));
        let (start, end) = hit.ranges[0];
        assert_eq!(&hit.text[start..end], "token");
    }

    #[test]
    fn skips_files_the_page_loaded_and_those_out_of_scope() {
        let files = [
            found(r"C:\Projects\app\src\main.tsx", "token", [0, 5]),
            found(r"C:\Projects\app\src\other.tsx", "token", [0, 5]),
            found(r"C:\Elsewhere\main.tsx", "token", [0, 5]),
        ];
        let loaded = HashSet::from(["src/main.tsx".to_owned()]);
        assert!(disk_hits(&files, &project(), &loaded, |_| false).is_empty());
        let hits = disk_hits(&files, &project(), &loaded, |_| true);
        let urls: Vec<&str> = hits.iter().map(|file| file.url.as_str()).collect();
        assert_eq!(urls, ["http://localhost:5173/src/other.tsx"]);
    }
}
