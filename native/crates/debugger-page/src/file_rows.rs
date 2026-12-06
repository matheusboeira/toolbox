use std::collections::{BTreeMap, HashSet};

use crate::urls::{is_internal_source, is_library_source, path_of};

pub const COLLAPSED_FOLDERS_KEY: &str = "toolbox.debugger.collapsedFolders";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileRow {
    Folder {
        path: String,
        count: usize,
        is_open: bool,
    },
    File {
        url: String,
        name: String,
        path: String,
    },
    Internal {
        count: usize,
    },
}

pub struct FileRowOptions<'a> {
    pub filter: &'a str,
    pub is_internal_shown: bool,
    pub collapsed_folders: &'a HashSet<String>,
}

struct FilePlace {
    url: String,
    path: String,
    folder: String,
    name: String,
}

fn place_of(url: &str) -> FilePlace {
    let path = path_of(url);
    let cut = path.rfind('/');
    let folder = cut.map_or("", |cut| &path[..cut]).trim_start_matches('/');
    let name = cut.map_or(path.as_str(), |cut| &path[cut + 1..]);
    FilePlace {
        url: url.to_owned(),
        folder: folder.to_owned(),
        name: name.to_owned(),
        path: path.clone(),
    }
}

pub fn is_hidden_by_filter(filter: &str, url: &str) -> bool {
    !path_of(url)
        .to_lowercase()
        .contains(&filter.trim().to_lowercase())
}

pub fn folder_of(url: &str) -> String {
    place_of(url).folder
}

/// A file the Files panel lists: one the page loaded, not a library's.
pub fn is_listed_file<T>(sources: &BTreeMap<String, T>, url: &str) -> bool {
    sources.contains_key(url) && !is_library_source(url)
}

fn file_row(place: FilePlace) -> FileRow {
    FileRow::File {
        url: place.url,
        name: place.name,
        path: place.path,
    }
}

/// While filtering, every folder opens, so the matches show whatever was collapsed.
/// shortcut: folders are a flat list, so collapsing `src/components` keeps `src/components/Form` open; upgrade to a
/// folder tree when nested folders get in the way.
fn folder_rows(places: Vec<FilePlace>, options: &FileRowOptions) -> Vec<FileRow> {
    let is_filtering = !options.filter.trim().is_empty();
    let mut folders: BTreeMap<String, Vec<FilePlace>> = BTreeMap::new();
    for place in places {
        folders.entry(place.folder.clone()).or_default().push(place);
    }
    folders
        .into_iter()
        .flat_map(|(path, files)| {
            let is_open = is_filtering || !options.collapsed_folders.contains(&path);
            let folder = FileRow::Folder {
                count: files.len(),
                path,
                is_open,
            };
            let shown = if is_open { files } else { Vec::new() };
            std::iter::once(folder).chain(shown.into_iter().map(file_row))
        })
        .collect()
}

/// Project files grouped under their folder, then the dev server's own files folded into one row.
pub fn file_rows<'url>(
    urls: impl Iterator<Item = &'url String>,
    options: &FileRowOptions,
) -> Vec<FileRow> {
    let mut places: Vec<FilePlace> = urls
        .filter(|url| !is_library_source(url) && !is_hidden_by_filter(options.filter, url))
        .map(|url| place_of(url))
        .collect();
    places.sort_by(|left, right| (&left.folder, &left.name).cmp(&(&right.folder, &right.name)));
    let (internal, project): (Vec<_>, Vec<_>) = places
        .into_iter()
        .partition(|place| is_internal_source(&place.url));
    let mut rows = folder_rows(project, options);
    if internal.is_empty() {
        return rows;
    }
    rows.push(FileRow::Internal {
        count: internal.len(),
    });
    if options.is_internal_shown {
        rows.extend(internal.into_iter().map(file_row));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_loaded_files_but_not_the_libraries() {
        let app = "http://h/src/app.ts".to_owned();
        let library = "http://h/node_modules/x.js".to_owned();
        let sources = BTreeMap::from([(app.clone(), ()), (library.clone(), ())]);

        assert!(is_listed_file(&sources, &app));
        assert!(!is_listed_file(&sources, &library));
        assert!(!is_listed_file(&sources, "http://h/src/only-on-disk.ts"));
        assert_eq!(folder_of(&app), "src");
    }

    fn urls(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| format!("http://h{path}")).collect()
    }

    #[test]
    fn groups_files_by_folder_and_folds_the_internal_ones() {
        let urls = urls(&[
            "/src/b.ts",
            "/src/a.ts",
            "/main.ts",
            "/@vite/client",
            "/node_modules/x.js",
        ]);
        let collapsed = HashSet::from(["src".to_owned()]);
        let options = FileRowOptions {
            filter: "",
            is_internal_shown: false,
            collapsed_folders: &collapsed,
        };

        let rows = file_rows(urls.iter(), &options);

        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows[0],
            FileRow::Folder {
                path: String::new(),
                count: 1,
                is_open: true
            }
        );
        assert_eq!(
            rows[2],
            FileRow::Folder {
                path: "src".to_owned(),
                count: 2,
                is_open: false
            }
        );
        assert_eq!(rows[3], FileRow::Internal { count: 1 });
    }

    #[test]
    fn opens_every_folder_while_filtering() {
        let urls = urls(&["/src/a.ts", "/src/b.ts"]);
        let collapsed = HashSet::from(["src".to_owned()]);
        let options = FileRowOptions {
            filter: "B.",
            is_internal_shown: false,
            collapsed_folders: &collapsed,
        };

        let rows = file_rows(urls.iter(), &options);

        assert_eq!(rows.len(), 2);
        assert!(matches!(&rows[1], FileRow::File { name, .. } if name == "b.ts"));
    }
}
