use std::collections::BTreeMap;

use crate::{breakpoints::Breakpoint, scripts::Source, urls::path_of};

/// `preview` is the line without its indentation, empty while the file is not loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakpointRow {
    pub breakpoint: Breakpoint,
    pub preview: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakpointGroup {
    pub source_url: String,
    pub name: String,
    pub folder: String,
    pub rows: Vec<BreakpointRow>,
}

/// Files in path order, each with its breakpoints by line.
pub fn breakpoint_groups(
    breakpoints: &[Breakpoint],
    sources: &BTreeMap<String, Source>,
) -> Vec<BreakpointGroup> {
    let mut sorted: Vec<&Breakpoint> = breakpoints.iter().collect();
    sorted.sort_by_key(|breakpoint| {
        let url = &breakpoint.source_url;
        (path_of(url), url.clone(), breakpoint.line)
    });
    let mut groups: Vec<BreakpointGroup> = Vec::new();
    for breakpoint in sorted {
        let preview = sources
            .get(&breakpoint.source_url)
            .and_then(|source| source.lines.get(breakpoint.line as usize))
            .map(|line| line.trim().to_owned())
            .unwrap_or_default();
        let row = BreakpointRow {
            breakpoint: breakpoint.clone(),
            preview,
        };
        match groups.last_mut() {
            Some(group) if group.source_url == breakpoint.source_url => group.rows.push(row),
            _ => groups.push(group_of(&breakpoint.source_url, row)),
        }
    }
    groups
}

fn group_of(source_url: &str, row: BreakpointRow) -> BreakpointGroup {
    let path = path_of(source_url);
    let path = path.trim_start_matches('/');
    let cut = path.rfind('/').map_or(0, |slash| slash + 1);
    BreakpointGroup {
        source_url: source_url.to_owned(),
        name: path[cut..].to_owned(),
        folder: path[..cut].to_owned(),
        rows: vec![row],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_file_in_path_order_with_previews() {
        let app = "http://h/src/App.tsx";
        let main = "http://h/src/api/main.ts";
        let source = Source {
            url: app.to_owned(),
            script_id: "1".to_owned(),
            source_index: Some(0),
            lines: vec!["a".to_owned(), "  b();".to_owned()].into(),
        };
        let sources = BTreeMap::from([(app.to_owned(), source)]);
        let breakpoints = [
            Breakpoint::new(main, 4),
            Breakpoint::new(app, 1),
            Breakpoint::new(app, 0),
        ];

        let groups = breakpoint_groups(&breakpoints, &sources);

        assert_eq!(groups.len(), 2);
        assert_eq!(
            (groups[0].name.as_str(), groups[0].folder.as_str()),
            ("App.tsx", "src/")
        );
        assert_eq!(groups[0].rows[0].preview, "a");
        assert_eq!(groups[0].rows[1].preview, "b();");
        assert_eq!(groups[1].rows[0].preview, "");
    }
}
