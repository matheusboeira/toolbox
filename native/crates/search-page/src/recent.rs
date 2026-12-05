use serde::{Deserialize, Serialize};

use crate::search_run::SearchMode;

pub const RECENT_KEY: &str = "toolbox.search.recentSearches";
pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSearch {
    pub text: String,
    pub mode: SearchMode,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_pinned: bool,
}

impl RecentSearch {
    pub fn new(text: &str, mode: SearchMode) -> Self {
        Self {
            text: text.to_owned(),
            mode,
            is_pinned: false,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        self.mode == other.mode && self.text.to_lowercase() == other.text.to_lowercase()
    }
}

/// Puts a finished search first, after the pinned ones: it replaces the searches it extends ("Sea" by "Search").
pub fn remember_search(list: &[RecentSearch], search: RecentSearch) -> Vec<RecentSearch> {
    let (pinned, unpinned): (Vec<_>, Vec<_>) =
        list.iter().cloned().partition(|kept| kept.is_pinned);
    if pinned.iter().any(|kept| kept.is_same(&search)) {
        return list.to_vec();
    }

    let text = search.text.to_lowercase();
    let is_replaced = |kept: &RecentSearch| {
        kept.mode == search.mode && text.starts_with(&kept.text.to_lowercase())
    };
    let others: Vec<RecentSearch> = unpinned
        .into_iter()
        .filter(|kept| !is_replaced(kept))
        .collect();
    let recent = std::iter::once(search).chain(others).take(MAX_RECENT);

    pinned.into_iter().chain(recent).collect()
}

pub fn toggle_pin(list: &[RecentSearch], search: &RecentSearch) -> Vec<RecentSearch> {
    let flipped = list.iter().map(|kept| RecentSearch {
        is_pinned: kept.is_pinned != kept.is_same(search),
        ..kept.clone()
    });
    let (pinned, unpinned): (Vec<_>, Vec<_>) = flipped.partition(|kept| kept.is_pinned);

    pinned.into_iter().chain(unpinned).collect()
}

pub fn clear_unpinned(list: &[RecentSearch]) -> Vec<RecentSearch> {
    list.iter()
        .filter(|search| search.is_pinned)
        .cloned()
        .collect()
}

/// The searches that contain what is typed, without the one typed exactly.
pub fn matching_searches<'list>(
    list: &'list [RecentSearch],
    typed: &str,
) -> Vec<&'list RecentSearch> {
    let wanted = typed.trim().to_lowercase();

    list.iter()
        .filter(|recent| {
            let text = recent.text.to_lowercase();
            text.contains(&wanted) && text != wanted
        })
        .collect()
}

/// The first search that goes on from what is typed, to show the rest of it greyed after the caret.
pub fn ghost_suggestion<'list>(
    list: &'list [RecentSearch],
    typed: &str,
) -> Option<&'list RecentSearch> {
    let wanted = typed.to_lowercase();
    if wanted.trim().is_empty() {
        return None;
    }

    list.iter().find(|recent| {
        recent.text.len() > typed.len() && recent.text.to_lowercase().starts_with(&wanted)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(text: &str) -> RecentSearch {
        RecentSearch::new(text, SearchMode::Content)
    }

    fn pinned(text: &str) -> RecentSearch {
        RecentSearch {
            is_pinned: true,
            ..search(text)
        }
    }

    fn texts(list: &[RecentSearch]) -> Vec<&str> {
        list.iter().map(|search| search.text.as_str()).collect()
    }

    #[test]
    fn remembers_newest_first_after_the_pinned_and_replaces_what_it_extends() {
        let list = vec![pinned("engine"), search("Sea"), search("other")];

        let remembered = remember_search(&list, search("Search"));

        assert_eq!(texts(&remembered), vec!["engine", "Search", "other"]);
    }

    #[test]
    fn keeps_a_pinned_search_where_it_is_and_at_most_the_limit() {
        let list = vec![pinned("Engine")];
        assert_eq!(remember_search(&list, search("engine")), list);

        let many: Vec<RecentSearch> = (0..MAX_RECENT)
            .map(|index| search(&format!("q{index}")))
            .collect();
        assert_eq!(remember_search(&many, search("new")).len(), MAX_RECENT);
    }

    #[test]
    fn pins_to_the_top_and_clears_only_the_unpinned() {
        let list = vec![search("a"), search("b")];

        let toggled = toggle_pin(&list, &search("b"));

        assert_eq!(toggled, vec![pinned("b"), search("a")]);
        assert_eq!(clear_unpinned(&toggled), vec![pinned("b")]);
    }

    #[test]
    fn suggests_searches_that_contain_or_continue_the_typed_text() {
        let list = vec![search("useSearch"), search("search"), search("other")];

        assert_eq!(matching_searches(&list, "Search").len(), 1);
        assert_eq!(
            ghost_suggestion(&list, "use").map(|found| found.text.as_str()),
            Some("useSearch")
        );
        assert!(ghost_suggestion(&list, "  ").is_none());
    }
}
