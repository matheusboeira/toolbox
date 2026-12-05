use serde::{Deserialize, Serialize};
use toolbox_core::search::FoundFile;

pub const FAVORITES_KEY: &str = "toolbox.search.favoriteFiles";

/// A favorite is stored without its size, so the list and the preview show none.
pub const UNKNOWN_SIZE: u64 = u64::MAX;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteFile {
    pub path: String,
    pub name: String,
}

impl FavoriteFile {
    pub fn as_found(&self) -> FoundFile {
        FoundFile {
            path: self.path.clone(),
            name: self.name.clone(),
            size: UNKNOWN_SIZE,
            modified_ms: 0,
            hits: Vec::new(),
        }
    }
}

pub fn toggle_favorite(list: &[FavoriteFile], path: &str, name: &str) -> Vec<FavoriteFile> {
    if list.iter().any(|kept| kept.path == path) {
        return list
            .iter()
            .filter(|kept| kept.path != path)
            .cloned()
            .collect();
    }

    list.iter()
        .cloned()
        .chain([FavoriteFile {
            path: path.to_owned(),
            name: name.to_owned(),
        }])
        .collect()
}

pub fn matching_favorites<'list>(
    list: &'list [FavoriteFile],
    typed: &str,
) -> Vec<&'list FavoriteFile> {
    let wanted = typed.trim().to_lowercase();

    list.iter()
        .filter(|favorite| favorite.name.to_lowercase().contains(&wanted))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_a_file_at_the_end_and_removes_it_again() {
        let added = toggle_favorite(&[], r"C:\a\main.rs", "main.rs");
        assert_eq!(added.len(), 1);

        assert!(toggle_favorite(&added, r"C:\a\main.rs", "main.rs").is_empty());
    }

    #[test]
    fn matches_favorites_by_name_ignoring_case() {
        let list = toggle_favorite(&[], r"C:\a\Main.rs", "Main.rs");

        assert_eq!(matching_favorites(&list, " main").len(), 1);
        assert!(matching_favorites(&list, "lib").is_empty());
    }
}
