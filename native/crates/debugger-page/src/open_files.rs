use std::collections::HashSet;

const MAX_HISTORY: usize = 50;
const MAX_RECENT_FILES: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub url: String,
    pub line: Option<u32>,
}

/// An unpinned tab is a preview: the next file opened takes its place, so browsing does not pile up tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTab {
    pub url: String,
    pub is_pinned: bool,
}

/// `reveals` counts visits, so opening the place already open scrolls back to it.
/// shortcut: kept for the session only, where the web UI stores them; store them when reopening matters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenFiles {
    pub tabs: Vec<FileTab>,
    pub current: Option<Place>,
    pub back: Vec<Place>,
    pub forward: Vec<Place>,
    pub reveals: u32,
}

fn with_tab(tabs: &[FileTab], url: &str) -> Vec<FileTab> {
    let mut tabs = tabs.to_vec();
    if tabs.iter().any(|tab| tab.url == url) {
        return tabs;
    }
    let tab = FileTab {
        url: url.to_owned(),
        is_pinned: false,
    };
    match tabs.iter().position(|tab| !tab.is_pinned) {
        Some(preview) => tabs[preview] = tab,
        None => tabs.push(tab),
    }
    tabs
}

fn with_entry(list: &[Place], place: Option<&Place>) -> Vec<Place> {
    let mut list: Vec<Place> = list.iter().chain(place).cloned().collect();
    let extra = list.len().saturating_sub(MAX_HISTORY);
    list.drain(..extra);
    list
}

impl OpenFiles {
    /// Opens a place and remembers the one left, for going back.
    pub fn visit(&self, place: Place) -> Self {
        if self.current.as_ref() == Some(&place) {
            return Self {
                reveals: self.reveals + 1,
                ..self.clone()
            };
        }
        Self {
            reveals: self.reveals + 1,
            tabs: with_tab(&self.tabs, &place.url),
            back: with_entry(&self.back, self.current.as_ref()),
            current: Some(place),
            forward: Vec::new(),
        }
    }

    /// Opens a place without a history entry, for following the paused line through steps.
    pub fn follow(&self, place: Place) -> Self {
        Self {
            reveals: self.reveals + 1,
            tabs: with_tab(&self.tabs, &place.url),
            current: Some(place),
            ..self.clone()
        }
    }

    pub fn go_back(&self) -> Self {
        let Some((place, back)) = self.back.split_last() else {
            return self.clone();
        };
        Self {
            reveals: self.reveals + 1,
            tabs: with_tab(&self.tabs, &place.url),
            forward: self.current.iter().chain(&self.forward).cloned().collect(),
            current: Some(place.clone()),
            back: back.to_vec(),
        }
    }

    pub fn go_forward(&self) -> Self {
        let Some((place, forward)) = self.forward.split_first() else {
            return self.clone();
        };
        Self {
            reveals: self.reveals + 1,
            tabs: with_tab(&self.tabs, &place.url),
            back: with_entry(&self.back, self.current.as_ref()),
            current: Some(place.clone()),
            forward: forward.to_vec(),
        }
    }

    pub fn pin(&self, url: &str) -> Self {
        let mut tabs = self.tabs.clone();
        if !tabs.iter().any(|tab| tab.url == url) {
            tabs.push(FileTab {
                url: url.to_owned(),
                is_pinned: true,
            });
        }
        for tab in tabs.iter_mut().filter(|tab| tab.url == url) {
            tab.is_pinned = true;
        }
        Self {
            tabs,
            ..self.clone()
        }
    }

    /// Closing the shown file shows its right neighbor, or else its left one.
    pub fn close(&self, url: &str) -> Self {
        let Some(index) = self.tabs.iter().position(|tab| tab.url == url) else {
            return self.clone();
        };
        let mut tabs = self.tabs.clone();
        tabs.remove(index);
        let is_current = self.current.as_ref().is_some_and(|place| place.url == url);
        if !is_current {
            return Self {
                tabs,
                ..self.clone()
            };
        }
        let neighbor = tabs
            .get(index)
            .or_else(|| index.checked_sub(1).and_then(|left| tabs.get(left)));
        let current = neighbor.map(|tab| Place {
            url: tab.url.clone(),
            line: None,
        });
        Self {
            tabs,
            current,
            ..self.clone()
        }
    }

    /// The files visited last, newest first, among those the page still loads.
    pub fn recent_urls(&self, is_loaded: impl Fn(&str) -> bool) -> Vec<String> {
        let mut seen = HashSet::new();
        self.forward
            .iter()
            .chain(self.back.iter().rev())
            .map(|place| place.url.as_str())
            .filter(|url| seen.insert(*url) && is_loaded(url))
            .take(MAX_RECENT_FILES)
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(url: &str) -> Place {
        Place {
            url: url.to_owned(),
            line: None,
        }
    }

    fn urls(files: &OpenFiles) -> Vec<&str> {
        files.tabs.iter().map(|tab| tab.url.as_str()).collect()
    }

    #[test]
    fn a_preview_tab_gives_way_to_the_next_file_unless_pinned() {
        let files = OpenFiles::default().visit(place("a")).visit(place("b"));
        assert_eq!(urls(&files), vec!["b"]);

        let files = files.pin("b").visit(place("c"));
        assert_eq!(urls(&files), vec!["b", "c"]);
    }

    #[test]
    fn recent_files_are_the_visited_ones_still_loaded_newest_first() {
        let files = ["a", "b", "a", "c", "d"]
            .into_iter()
            .fold(OpenFiles::default(), |files, url| files.visit(place(url)));
        assert_eq!(files.recent_urls(|url| url != "b"), ["c", "a"]);
    }

    #[test]
    fn goes_back_and_forward_through_visits() {
        let files = OpenFiles::default().visit(place("a")).visit(place("b"));

        let back = files.go_back();
        assert_eq!(back.current, Some(place("a")));
        assert_eq!(back.go_forward().current, Some(place("b")));
    }

    #[test]
    fn closing_the_shown_file_shows_a_neighbor() {
        let files = OpenFiles::default()
            .visit(place("a"))
            .pin("a")
            .visit(place("b"))
            .pin("b");

        let closed = files.close("b");

        assert_eq!(closed.current, Some(place("a")));
        assert!(closed.close("a").current.is_none());
    }
}
