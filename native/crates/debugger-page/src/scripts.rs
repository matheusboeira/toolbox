use std::sync::Arc;

use crate::{
    source_map::{Mapping, RawSourceMap, generated_position, original_position},
    urls::{resolve_source, script_url_pattern},
};

/// A script the page runs; with a source map, the original files it was built from.
#[derive(Clone, Debug, Default)]
pub struct LoadedScript {
    pub script_id: String,
    pub url: String,
    pub sources: Vec<String>,
    pub mappings: Option<Vec<Mapping>>,
}

/// A file the code view can show: an original file of a script's map (`source_index`), or a script itself.
#[derive(Clone, Debug)]
pub struct Source {
    pub url: String,
    pub script_id: String,
    pub source_index: Option<usize>,
    pub lines: Arc<[String]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLine {
    pub source_url: String,
    pub line: u32,
}

/// Where the browser places a breakpoint asked for an original `line`; `line` is where it really lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakpointTarget {
    pub url_regex: String,
    pub line_number: u32,
    pub column_number: u32,
    pub line: u32,
}

impl LoadedScript {
    pub fn new(script_id: &str, url: &str) -> Self {
        Self {
            script_id: script_id.to_owned(),
            url: url.to_owned(),
            ..Self::default()
        }
    }

    /// Takes the map in and hands back the original files whose text it carries.
    pub fn read_map(&mut self, map: RawSourceMap) -> Vec<Source> {
        self.sources = map
            .sources
            .iter()
            .map(|source| resolve_source(source, map.source_root.as_deref(), &self.url))
            .collect();
        self.mappings = Some(crate::source_map::decode_mappings(&map.mappings));
        self.sources
            .iter()
            .zip(map.sources_content)
            .enumerate()
            .filter_map(|(source_index, (url, content))| {
                Some(Source {
                    url: url.clone(),
                    script_id: self.script_id.clone(),
                    source_index: Some(source_index),
                    lines: source_lines(&content?),
                })
            })
            .collect()
    }

    pub fn source_line(&self, line: u32, column: u32) -> SourceLine {
        let mapped = self.mappings.as_deref().and_then(|mappings| {
            let mapping = original_position(mappings, line, column)?;
            let source_url = self.sources.get(mapping.source_index)?;
            Some(SourceLine {
                source_url: source_url.clone(),
                line: mapping.original_line,
            })
        });
        mapped.unwrap_or_else(|| SourceLine {
            source_url: self.url.clone(),
            line,
        })
    }

    pub fn breakpoint_target(&self, source: &Source, line: u32) -> Option<BreakpointTarget> {
        let url_regex = script_url_pattern(&self.url);
        let Some(source_index) = source.source_index else {
            return Some(BreakpointTarget {
                url_regex,
                line_number: line,
                column_number: 0,
                line,
            });
        };
        let mapping = generated_position(self.mappings.as_deref()?, source_index, line)?;
        Some(BreakpointTarget {
            url_regex,
            line_number: mapping.generated_line,
            column_number: mapping.generated_column,
            line: mapping.original_line,
        })
    }
}

pub fn source_lines(text: &str) -> Arc<[String]> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_map::parse_source_map;

    fn mapped_script() -> (LoadedScript, Vec<Source>) {
        let map = parse_source_map(
            r#"{"sources":["app.ts"],"sourcesContent":["a\r\nb\nc\nd"],"mappings":"AAAA,IACE;;EAEF"}"#,
        )
        .expect("a map");
        let mut script = LoadedScript::new("7", "http://h/src/app.ts?t=1");
        let sources = script.read_map(map);
        (script, sources)
    }

    #[test]
    fn reads_the_original_files_of_a_map() {
        let (_, sources) = mapped_script();

        assert_eq!(sources[0].url, "http://h/src/app.ts");
        assert_eq!(*sources[0].lines, ["a", "b", "c", "d"]);
    }

    #[test]
    fn maps_pauses_and_breakpoints_between_generated_and_original_lines() {
        let (script, sources) = mapped_script();

        assert_eq!(script.source_line(2, 5).line, 3);
        let target = script.breakpoint_target(&sources[0], 2).expect("a target");
        assert_eq!(
            (target.line_number, target.column_number, target.line),
            (2, 2, 3)
        );
        assert!(script.breakpoint_target(&sources[0], 4).is_none());
    }
}
