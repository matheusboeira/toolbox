use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use gpui::Task;
use serde_json::{Value, json};

use crate::{
    file_hunks::FileHunk,
    file_hunks::file_hunks,
    function_patch::PatchError,
    line_edit::{
        CompiledFunction, GeneratedRegion, LineEdit, LineRange, edit_at, edited_line_count,
        generated_regions, is_verbatim, range_label, region_text, saved_lines_of, whole_lines,
        without_overlapping,
    },
    mock_rules::{base64_of, exact_url_pattern},
    recompile::Recompiler,
    scripts::{Source, source_lines},
    served_script::{map_with_mappings, served_script},
    source_map::Mapping,
    stored_edits::WrittenParts,
    urls::path_of,
};

/// A script as the server built it, with the map it came with: the base every edit of it is laid over.
pub(crate) struct BuiltScript {
    pub text: String,
    pub lines: Vec<String>,
    pub mappings: Vec<Mapping>,
    pub map_url: Option<String>,
    pub map_text: Option<String>,
}

impl BuiltScript {
    pub fn new(
        text: String,
        mappings: Vec<Mapping>,
        map: (Option<String>, Option<String>),
    ) -> Self {
        Self {
            lines: text.split('\n').map(str::to_owned).collect(),
            text,
            mappings,
            map_url: map.0,
            map_text: map.1,
        }
    }

    fn served_urls(&self, script_url: &str) -> Vec<String> {
        [Some(script_url.to_owned()), self.map_url.clone()]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// Only the file the server sent when the edit was made (the built script, or its map) takes `served` in its place.
/// `served` is base64 already, as the browser takes it, so a reload encodes nothing.
pub(crate) struct Override {
    pub built: Arc<BuiltScript>,
    pub is_map: bool,
    pub served: Arc<str>,
}

impl Override {
    pub fn original(&self) -> &str {
        if self.is_map {
            return self.built.map_text.as_deref().unwrap_or_default();
        }
        &self.built.text
    }
}

/// What one script's served copy is built from, in the background: a large bundle takes seconds.
pub(crate) struct Serving {
    pub script_url: String,
    built: Arc<BuiltScript>,
    own: Vec<LineEdit>,
}

impl Serving {
    pub fn overrides(&self) -> Vec<(String, Override)> {
        let served = served_script(&self.built.lines, &self.built.mappings, &self.own);
        let mut overrides = vec![(
            self.script_url.clone(),
            Override {
                built: Arc::clone(&self.built),
                is_map: false,
                served: base64_of(&served.text).into(),
            },
        )];
        if let (Some(map_url), Some(map_text)) = (&self.built.map_url, &self.built.map_text) {
            let map = Override {
                built: Arc::clone(&self.built),
                is_map: true,
                served: base64_of(&map_with_mappings(map_text, &served.mappings)).into(),
            };
            overrides.push((map_url.clone(), map));
        }
        overrides
    }
}

/// The whole file as typed, waiting for its script as built when this is the script's first edit.
pub(crate) struct PendingEdit {
    pub source_url: String,
    pub text: String,
    pub script_text: Option<String>,
}

/// Edits are not run in place: the browser no longer swaps a running script's code, so the edited script is served
/// in place of the original on the page's next load.
#[derive(Default)]
pub(crate) struct LineEdits {
    pub edits: Vec<LineEdit>,
    pub is_reload_pending: bool,
    pub built_scripts: HashMap<String, Arc<BuiltScript>>,
    /// The lines of each edited original file as built, before any edit was laid over them.
    pub built_lines: HashMap<String, Vec<String>>,
    pub map_urls: HashMap<String, String>,
    pub overrides: HashMap<String, Override>,
    /// The served copies being built, one per script: a newer edit drops the older build.
    pub serving: HashMap<String, Task<()>>,
    pub pending: Option<PendingEdit>,
    /// The page's origin, which names where its edits are kept.
    pub origin: Option<String>,
    pub written_parts: WrittenParts,
    /// The last write of the kept edits, which the next one waits for.
    pub storing: Option<Task<()>>,
}

/// The edits of a typed file, all served at once: `next` is every edit kept, `shown` what the code view lays over
/// the file's lines, earlier edits typed back as built included.
pub(crate) struct FileEdit {
    pub next: Vec<LineEdit>,
    pub shown: Vec<LineEdit>,
}

impl LineEdits {
    pub fn built_source_lines(&mut self, source: &Source) -> Vec<String> {
        self.built_lines
            .entry(source.url.clone())
            .or_insert_with(|| source.lines.to_vec())
            .clone()
    }

    pub fn fetch_patterns(&self) -> Vec<Value> {
        self.overrides
            .keys()
            .map(|url| json!({ "urlPattern": exact_url_pattern(url), "requestStage": "Response" }))
            .collect()
    }

    /// Serves the script as built when no edit is left, at once; else hands back what to build its served copy from.
    pub fn serving(&mut self, script_url: &str) -> Option<Serving> {
        let built = self.built_scripts.get(script_url)?;
        let own: Vec<LineEdit> = self
            .edits
            .iter()
            .filter(|edit| edit.script_url == script_url)
            .cloned()
            .collect();
        if own.is_empty() {
            for url in built.served_urls(script_url) {
                self.overrides.remove(&url);
            }
            return None;
        }
        Some(Serving {
            script_url: script_url.to_owned(),
            built: Arc::clone(built),
            own,
        })
    }

    #[cfg(test)]
    pub fn serve(&mut self, script_url: &str) {
        if let Some(serving) = self.serving(script_url) {
            self.overrides.extend(serving.overrides());
        }
    }

    /// The server sent something other than the file the edits were made on, so they no longer fit it. Hands back
    /// the script whose edits were dropped.
    pub fn drop_stale(&mut self, url: &str) -> Option<String> {
        let script_url = self
            .built_scripts
            .iter()
            .find(|(script, built)| *script == url || built.map_url.as_deref() == Some(url))
            .map(|(script, _)| script.clone())?;
        let built = self.built_scripts.remove(&script_url)?;
        for edit in self
            .edits
            .iter()
            .filter(|edit| edit.script_url == script_url)
        {
            self.built_lines.remove(&edit.source_url);
        }
        self.edits.retain(|edit| edit.script_url != script_url);
        self.serving.remove(&script_url);
        for served in built.served_urls(&script_url) {
            self.overrides.remove(&served);
        }
        Some(script_url)
    }

    /// A script loaded without an edit was built anew.
    pub fn note_script(&mut self, script_url: &str, map_url: Option<String>) {
        if !self.overrides.contains_key(script_url) {
            self.built_scripts.remove(script_url);
        }
        if let Some(map_url) = map_url {
            self.map_urls.insert(script_url.to_owned(), map_url);
        }
    }

    /// Reloaded sources come back as built: the edits served with their script are laid over them again, and the
    /// edits of a script that loaded without them are gone. `batch` names each source's script: a source brought by
    /// another script (a hot update, `?t=` changed) is a new build its edits no longer fit.
    pub fn sources_loaded(
        &mut self,
        batch: &HashMap<String, String>,
        sources: &mut BTreeMap<String, Source>,
    ) {
        let overrides = &self.overrides;
        let is_kept = |edit: &LineEdit| match batch.get(&edit.source_url) {
            None => true,
            Some(script_url) => {
                *script_url == edit.script_url && overrides.contains_key(&edit.script_url)
            }
        };
        let served: Vec<LineEdit> = self
            .edits
            .iter()
            .filter(|edit| batch.contains_key(&edit.source_url) && is_kept(edit))
            .cloned()
            .collect();
        self.edits.retain(is_kept);
        for url in batch.keys() {
            if !served.iter().any(|edit| &edit.source_url == url) {
                self.built_lines.remove(url);
            }
        }
        // A script without a map is read back from the browser as served, with its edits in it already.
        let overlaid: Vec<LineEdit> = served
            .into_iter()
            .filter(|edit| {
                sources
                    .get(&edit.source_url)
                    .is_some_and(|source| source.source_index.is_some())
            })
            .collect();
        crate::line_edit::with_edited_lines(sources, &overlaid);
    }
}

/// Only code the compiler left as written takes an edit as written.
fn regions_of(
    source: &Source,
    built: &BuiltScript,
    ranges: &[LineRange],
    source_lines: &[String],
) -> Vec<Option<GeneratedRegion>> {
    let regions = match source.source_index {
        None => ranges
            .iter()
            .map(|&range| Some(whole_lines(&built.lines, range)))
            .collect(),
        Some(index) => generated_regions(&built.mappings, index, ranges, &built.lines),
    };
    regions
        .into_iter()
        .zip(ranges)
        .map(|(region, range)| {
            let region = region?;
            let compiled = source_lines.get(range.first..=range.last)?.join("\n");
            is_verbatim(&compiled, &region_text(&built.lines, region)).then_some(region)
        })
        .collect()
}

/// The lines nothing was applied to, and why when compiling the function they are in failed.
#[derive(Debug)]
pub(crate) struct Refusal {
    pub lines: String,
    pub reason: Option<PatchError>,
}

type Placed = (GeneratedRegion, Option<CompiledFunction>);

/// The edited function compiled, as the bundler may have rewritten its code. Code the compiler left as written takes
/// the edit as typed, outside a function too.
fn placed(
    hunk: &FileHunk,
    region: Option<GeneratedRegion>,
    recompiler: Option<&Recompiler>,
    compiled: &[String],
) -> Result<Placed, Option<PatchError>> {
    let recompiled = recompiler.map(|recompiler| recompiler.recompiled(hunk, compiled));
    match (recompiled, region) {
        (Some(Ok((region, function))), _) => Ok((region, Some(function))),
        (_, Some(region)) => Ok((region, None)),
        (Some(Err(error)), None) => Err(Some(error)),
        (None, None) => Err(None),
    }
}

fn refusal_of(
    hunks: &[FileHunk],
    placed: &[Result<Placed, Option<PatchError>>],
) -> Option<Refusal> {
    let refused: Vec<(&FileHunk, &Option<PatchError>)> = hunks
        .iter()
        .zip(placed)
        .filter_map(|(hunk, placed)| placed.as_ref().err().map(|reason| (hunk, reason)))
        .collect();
    let lines: Vec<String> = refused
        .iter()
        .map(|(hunk, _)| range_label(hunk.range))
        .collect();
    let reason = refused.into_iter().find_map(|(_, reason)| {
        reason
            .as_ref()
            .filter(|reason| !matches!(reason, PatchError::OutsideFunction | PatchError::NoChange))
            .cloned()
    });
    (!lines.is_empty()).then(|| Refusal {
        lines: lines.join(", "),
        reason,
    })
}

/// Each stretch the typed file changes becomes a block edit, all or none: a stretch that can't be compiled or served
/// as written refuses the whole file, named by its lines. Earlier edits no stretch touches were typed back as built.
pub(crate) fn file_edit(
    (source, built, script_url): (&Source, &BuiltScript, &str),
    compiled: &[String],
    all: &[LineEdit],
    text: &str,
) -> Result<FileEdit, Refusal> {
    let earlier: Vec<LineEdit> = all
        .iter()
        .filter(|edit| edit.source_url == source.url)
        .cloned()
        .collect();
    let recompiler = Recompiler::new(built, source);
    let hunks = file_hunks(compiled, &source_lines(text), &earlier);
    let hunks = match &recompiler {
        Some(recompiler) => recompiler.function_hunks(hunks, compiled),
        None => hunks,
    };
    let ranges: Vec<LineRange> = hunks.iter().map(|hunk| hunk.range).collect();
    let regions = regions_of(source, built, &ranges, compiled);
    let placed: Vec<_> = hunks
        .iter()
        .zip(regions)
        .map(|(hunk, region)| placed(hunk, region, recompiler.as_ref(), compiled))
        .collect();
    if let Some(refusal) = refusal_of(&hunks, &placed) {
        return Err(refusal);
    }
    let edits = hunks.iter().zip(placed.into_iter().flatten()).map(
        |(hunk, (region, compiled_function))| {
            let compiled_lines = compiled[hunk.range.first..=hunk.range.last].to_vec();
            LineEdit {
                source_url: source.url.clone(),
                script_url: script_url.to_owned(),
                first_line: hunk.range.first,
                saved_lines: saved_lines_of(&earlier, &source.url, hunk.range, &compiled_lines),
                compiled_lines,
                text: hunk.text.clone(),
                region,
                compiled: compiled_function,
            }
        },
    );
    let typed_back = earlier
        .iter()
        .filter(|edit| !ranges.iter().any(|&range| edit.overlaps(range)))
        .map(LineEdit::typed_back);
    let shown: Vec<LineEdit> = edits.chain(typed_back).collect();
    let next = all
        .iter()
        .filter(|edit| edit.source_url != source.url)
        .chain(shown.iter().filter(|edit| !edit.is_settled()))
        .cloned()
        .collect();
    Ok(FileEdit { next, shown })
}

/// Every edit of the files typed back as built, which undoes them.
pub(crate) fn restored_files(all: &[LineEdit], source_urls: &HashSet<String>) -> FileEdit {
    let restored: Vec<LineEdit> = all
        .iter()
        .filter(|edit| source_urls.contains(&edit.source_url))
        .map(LineEdit::typed_back)
        .collect();
    let next = all
        .iter()
        .filter(|edit| !source_urls.contains(&edit.source_url))
        .chain(restored.iter().filter(|edit| !edit.is_settled()))
        .cloned()
        .collect();
    FileEdit {
        next,
        shown: restored,
    }
}

/// A file whose code differs from the build; `first_line` counts from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EditedFile {
    pub url: String,
    pub line_count: usize,
    pub first_line: usize,
}

fn first_changed_line(edits: &[&LineEdit]) -> usize {
    edits
        .iter()
        .flat_map(|edit| {
            edit.edited_rows()
                .into_iter()
                .zip(&edit.compiled_lines)
                .enumerate()
                .filter(|(_, (row, compiled))| row.as_deref() != Some(compiled.as_str()))
                .map(|(index, _)| edit.first_line + index)
                .collect::<Vec<_>>()
        })
        .min()
        .unwrap_or_default()
}

/// Sorted by path.
pub(crate) fn edited_files(all: &[LineEdit]) -> Vec<EditedFile> {
    let urls: BTreeSet<&str> = all.iter().map(|edit| edit.source_url.as_str()).collect();
    let mut files: Vec<EditedFile> = urls
        .into_iter()
        .map(|url| {
            let own: Vec<&LineEdit> = all.iter().filter(|edit| edit.source_url == url).collect();
            EditedFile {
                url: url.to_owned(),
                line_count: edited_line_count(all, url),
                first_line: first_changed_line(&own),
            }
        })
        .filter(|file| file.line_count > 0)
        .collect();
    files.sort_by_key(|file| path_of(&file.url));
    files
}

/// The edit on the line typed back as the disk has it; none when the line's edit matches the disk already.
pub(crate) fn restored_block(all: &[LineEdit], source_url: &str, line: usize) -> Option<FileEdit> {
    let edit = edit_at(all, source_url, line).filter(|edit| edit.has_changes())?;
    let saved: Vec<&str> = edit
        .saved_lines
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    let restored = LineEdit {
        text: saved.join("\n"),
        compiled: None,
        ..edit.clone()
    };
    // Saved lines come from the build today, so this never refuses. Lines from elsewhere would have to be compiled
    // before taking a compiled edit's place: served as typed they would overwrite the whole compiled function.
    if edit.compiled.is_some() && !restored.is_as_built() {
        return None;
    }
    let mut next = without_overlapping(all, source_url, edit.range());
    if !restored.is_settled() {
        next.push(restored.clone());
    }
    Some(FileEdit {
        next,
        shown: vec![restored],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_map::decode_mappings;

    const SCRIPT_URL: &str = "http://h/src/app.ts";

    fn served_text(edits: &LineEdits) -> String {
        let served = crate::source_map::decode_base64(&edits.overrides[SCRIPT_URL].served);
        String::from_utf8(served.expect("base64")).expect("text")
    }

    fn strings(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    /// `app.ts` built line for line, with an import the compiler rewrote on its first line.
    fn fixture() -> (Source, BuiltScript) {
        let source = Source {
            url: "http://h/src/app.ts?orig".to_owned(),
            script_id: "1".to_owned(),
            source_index: Some(0),
            lines: strings(&["import { a } from './a';", "const x = 1;", "run(x);"]).into(),
        };
        let built = BuiltScript::new(
            "import { a } from \"/src/a.ts\";\nconst x = 1;\nrun(x);".to_owned(),
            decode_mappings("AAAA;AACA;AACA"),
            (None, None),
        );
        (source, built)
    }

    #[test]
    fn turns_a_typed_file_into_served_edits() {
        let (source, built) = fixture();
        let compiled = source.lines.clone();
        let typed = "import { a } from './a';\nconst x = 2;\nrun(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &compiled, &[], typed).unwrap();
        assert_eq!(edit.next.len(), 1);
        assert_eq!(edit.next[0].first_line, 1);
        assert_eq!(edit.next[0].text, "const x = 2;");

        let mut edits = LineEdits {
            edits: edit.next,
            ..LineEdits::default()
        };
        edits
            .built_scripts
            .insert(SCRIPT_URL.to_owned(), Arc::new(built));
        edits.serve(SCRIPT_URL);
        assert_eq!(
            served_text(&edits),
            "import { a } from \"/src/a.ts\";\nconst x = 2;\nrun(x);"
        );
        assert_eq!(edits.fetch_patterns().len(), 1);
    }

    #[test]
    fn shows_a_served_script_without_a_map_as_the_browser_has_it() {
        let (mut source, built) = fixture();
        source.url = SCRIPT_URL.to_owned();
        source.source_index = None;
        let typed = "import { a } from './a';\nconst x = 1;\nconst y = 2;\nrun(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed).unwrap();
        let mut edits = LineEdits {
            edits: edit.next,
            ..LineEdits::default()
        };
        edits
            .built_scripts
            .insert(SCRIPT_URL.to_owned(), Arc::new(built));
        edits.serve(SCRIPT_URL);
        let served = served_text(&edits);
        let reloaded = Source {
            lines: crate::scripts::source_lines(&served),
            ..source
        };
        let mut sources = BTreeMap::from([(SCRIPT_URL.to_owned(), reloaded)]);

        let batch = HashMap::from([(SCRIPT_URL.to_owned(), SCRIPT_URL.to_owned())]);
        edits.sources_loaded(&batch, &mut sources);

        assert_eq!(sources[SCRIPT_URL].lines.join("\n"), served);
        assert_eq!(edits.edits.len(), 1);

        let updated = HashMap::from([(SCRIPT_URL.to_owned(), format!("{SCRIPT_URL}?t=2"))]);
        edits.sources_loaded(&updated, &mut sources);
        assert!(edits.edits.is_empty());
    }

    #[test]
    fn refuses_a_file_whose_change_the_compiler_rewrote() {
        let (source, built) = fixture();
        let typed = "import { b } from './a';\nconst x = 1;\nrun(x);";
        let refused = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed);
        assert_eq!(
            refused.err().map(|refusal| refusal.lines).as_deref(),
            Some("1")
        );
    }

    #[test]
    fn drops_the_edits_of_a_script_the_server_changed() {
        let (source, built) = fixture();
        let typed = "import { a } from './a';\nconst x = 2;\nrun(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed).unwrap();
        let mut edits = LineEdits {
            edits: edit.next,
            ..LineEdits::default()
        };
        edits
            .built_scripts
            .insert(SCRIPT_URL.to_owned(), Arc::new(built));
        edits.serve(SCRIPT_URL);
        assert_eq!(edits.drop_stale(SCRIPT_URL).as_deref(), Some(SCRIPT_URL));
        assert!(edits.edits.is_empty() && edits.overrides.is_empty());
    }

    #[test]
    fn undoes_every_edit_of_a_file() {
        let (source, built) = fixture();
        let typed = "import { a } from './a';\nconst x = 2;\nrun(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed).unwrap();
        let restored = restored_files(&edit.next, &HashSet::from([source.url.clone()]));
        assert!(restored.next.is_empty());
        assert_eq!(restored.shown[0].text, "const x = 1;");
    }

    #[test]
    fn undoes_only_the_block_on_the_line() {
        let (source, built) = fixture();
        let typed = "import { a } from './a';\nconst x = 2;\nrun(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed).unwrap();
        assert!(restored_block(&edit.next, &source.url, 0).is_none());

        let restored = restored_block(&edit.next, &source.url, 1).unwrap();
        assert!(restored.next.is_empty());
        assert_eq!(restored.shown[0].text, "const x = 1;");
    }

    #[test]
    fn lists_edited_files_by_path_from_their_first_changed_line() {
        let (source, built) = fixture();
        let typed = "import { a } from './a';
const x = 2;
run(x);";
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], typed).unwrap();
        let files = edited_files(&edit.next);
        assert_eq!(
            files,
            [EditedFile {
                url: source.url.clone(),
                line_count: 1,
                first_line: 1,
            }]
        );
        assert!(
            edited_files(&restored_files(&edit.next, &HashSet::from([source.url])).next).is_empty()
        );
    }
}
