use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    io,
    path::Path,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use toolbox_core::edit_store;

use crate::{
    line_edit::LineEdit,
    line_edits::BuiltScript,
    source_map::{decode_mappings, encode_mappings},
};

const STORED_VERSION: u64 = 2;
const PART_KINDS: [&str; 3] = ["script", "mappings", "map"];
const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

/// `part` names the files holding the built script, its mappings and its map, written once per built script: a large
/// bundle's are hundreds of megabytes, too big to write again on every edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredScript {
    pub url: String,
    pub part: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_url: Option<String>,
    pub has_map: bool,
}

/// What a later session needs to serve the edits again and to keep editing over them, in the web UI's format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredEdits {
    pub version: u64,
    pub scripts: Vec<StoredScript>,
    pub source_lines: Vec<(String, Vec<String>)>,
    pub edits: Vec<LineEdit>,
}

/// The built scripts already on disk, by part, so the same one is never written twice.
pub(crate) type WrittenParts = Arc<Mutex<HashMap<String, Arc<BuiltScript>>>>;

/// One write of an origin's edits: `stored` is `None` once none is left.
pub(crate) struct KeptEdits {
    pub origin: String,
    pub stored: Option<String>,
    pub builts: Vec<(String, Arc<BuiltScript>)>,
}

/// An origin's edits read back, with the built script of each `(url, part)`.
pub(crate) struct RestoredEdits {
    pub stored: StoredEdits,
    pub builts: Vec<(String, String, Arc<BuiltScript>)>,
}

/// shortcut: a 32-bit FNV-1a hash and the URL's length name a script's parts, so two scripts could share a name;
/// use a longer hash if the edits of many pages ever pile up.
pub(crate) fn part_name(origin: &str, script_url: &str) -> String {
    let hash = format!("{origin} {script_url}")
        .chars()
        .fold(FNV_OFFSET, |hash, character| {
            (hash ^ u32::from(character)).wrapping_mul(FNV_PRIME)
        });
    // The web UI counts the URL's length in UTF-16 units, and the names must match its.
    format!("{hash:08x}{:x}", script_url.encode_utf16().count())
}

fn part_file(part: &str, kind: &str) -> String {
    format!("{part}-{kind}")
}

fn part_texts<'built>(part: &str, built: &'built BuiltScript) -> Vec<(String, Cow<'built, str>)> {
    let mut texts = vec![
        (
            part_file(part, "script"),
            Cow::Borrowed(built.text.as_str()),
        ),
        (
            part_file(part, "mappings"),
            Cow::Owned(encode_mappings(&built.mappings)),
        ),
    ];
    if let Some(map_text) = &built.map_text {
        texts.push((part_file(part, "map"), Cow::Borrowed(map_text.as_str())));
    }
    texts
}

/// Only edits served in place of a known built script are kept; `None` when none is.
pub(crate) fn stored_edits(
    edits: &[LineEdit],
    built_scripts: &HashMap<String, Arc<BuiltScript>>,
    built_lines: &HashMap<String, Vec<String>>,
    origin: &str,
) -> Option<StoredEdits> {
    let kept: Vec<LineEdit> = edits
        .iter()
        .filter(|edit| built_scripts.contains_key(&edit.script_url))
        .cloned()
        .collect();
    if kept.is_empty() {
        return None;
    }
    let mut script_urls: Vec<&str> = kept.iter().map(|edit| edit.script_url.as_str()).collect();
    script_urls.sort_unstable();
    script_urls.dedup();
    let source_urls: HashSet<&str> = kept.iter().map(|edit| edit.source_url.as_str()).collect();
    let source_lines: BTreeMap<&String, &Vec<String>> = built_lines
        .iter()
        .filter(|(url, _)| source_urls.contains(url.as_str()))
        .collect();
    Some(StoredEdits {
        version: STORED_VERSION,
        scripts: script_urls
            .into_iter()
            .filter_map(|url| {
                let built = built_scripts.get(url)?;
                Some(StoredScript {
                    url: url.to_owned(),
                    part: part_name(origin, url),
                    map_url: built.map_url.clone(),
                    has_map: built.map_text.is_some(),
                })
            })
            .collect(),
        source_lines: source_lines
            .into_iter()
            .map(|(url, lines)| (url.clone(), lines.clone()))
            .collect(),
        edits: kept,
    })
}

/// Another version, from an older Toolbox, is left alone. A damaged file is an error, so the user hears of it.
pub(crate) fn parsed_stored_edits(text: &str) -> io::Result<Option<StoredEdits>> {
    let damaged = |error| io::Error::new(io::ErrorKind::InvalidData, error);
    let value: Value = serde_json::from_str(text).map_err(damaged)?;
    if value["version"].as_u64() != Some(STORED_VERSION) {
        return Ok(None);
    }
    let mut stored: StoredEdits = serde_json::from_value(value).map_err(damaged)?;
    stored.edits.retain(LineEdit::is_well_formed);
    Ok(Some(stored))
}

/// The parts first, so the stored edits never name a part not written yet; then the parts no edit needs any more go.
pub(crate) fn write_kept(
    folder: &Path,
    kept: &KeptEdits,
    written: &WrittenParts,
) -> io::Result<()> {
    let mut written = written.lock().map_err(|_| io::Error::other("poisoned"))?;
    for (part, built) in &kept.builts {
        if written
            .get(part)
            .is_some_and(|known| Arc::ptr_eq(known, built))
        {
            continue;
        }
        for (name, text) in part_texts(part, built) {
            edit_store::write_part(folder, &name, text.as_bytes())?;
        }
        written.insert(part.clone(), built.clone());
    }
    edit_store::write(folder, &kept.origin, kept.stored.as_deref())?;
    let unused: Vec<String> = written
        .keys()
        .filter(|part| !kept.builts.iter().any(|(kept_part, _)| kept_part == *part))
        .cloned()
        .collect();
    for part in unused {
        written.remove(&part);
        for kind in PART_KINDS {
            edit_store::remove_part(folder, &part_file(&part, kind))?;
        }
    }
    Ok(())
}

fn read_text(folder: &Path, name: &str) -> io::Result<String> {
    String::from_utf8(edit_store::read_part(folder, name)?)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn read_built(folder: &Path, script: &StoredScript) -> io::Result<BuiltScript> {
    let text = read_text(folder, &part_file(&script.part, "script"))?;
    let mappings = read_text(folder, &part_file(&script.part, "mappings"))?;
    let map_text = if script.has_map {
        Some(read_text(folder, &part_file(&script.part, "map"))?)
    } else {
        None
    };
    Ok(BuiltScript::new(
        text,
        decode_mappings(&mappings),
        (script.map_url.clone(), map_text),
    ))
}

pub(crate) fn read_kept(folder: &Path, origin: &str) -> io::Result<Option<RestoredEdits>> {
    let Some(text) = edit_store::read(folder, origin)? else {
        return Ok(None);
    };
    let Some(stored) = parsed_stored_edits(&text)? else {
        return Ok(None);
    };
    let builts = stored
        .scripts
        .iter()
        .map(|script| {
            let built = read_built(folder, script)?;
            Ok((script.url.clone(), script.part.clone(), Arc::new(built)))
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Some(RestoredEdits { stored, builts }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line_edit::GeneratedRegion;

    const ORIGIN: &str = "http://localhost:5173";
    const SCRIPT_URL: &str = "http://localhost:5173/src/main.tsx?t=1";

    fn edit() -> LineEdit {
        LineEdit {
            source_url: "http://localhost:5173/src/main.tsx".to_owned(),
            script_url: SCRIPT_URL.to_owned(),
            first_line: 1,
            compiled_lines: vec!["const x = 1;".to_owned()],
            saved_lines: vec![Some("const x = 1;".to_owned())],
            text: "const x = 2;".to_owned(),
            region: GeneratedRegion {
                start_line: 1,
                start_column: 0,
                end_line: 1,
                end_column: 12,
            },
            compiled: None,
        }
    }

    fn built() -> Arc<BuiltScript> {
        Arc::new(BuiltScript::new(
            "import a;\nconst x = 1;".to_owned(),
            decode_mappings("AAAA;AACA"),
            (None, None),
        ))
    }

    #[test]
    fn names_parts_as_the_web_ui_does() {
        assert_eq!(part_name(ORIGIN, SCRIPT_URL), "02d2ffd226");
        assert_eq!(part_name("http://h", "http://h/ção.js"), "5bf88924f");
    }

    #[test]
    fn keeps_edits_and_reads_them_back() {
        let folder = tempfile::tempdir().unwrap();
        let scripts = HashMap::from([(SCRIPT_URL.to_owned(), built())]);
        let lines = HashMap::from([(
            edit().source_url,
            vec!["a".to_owned(), "const x = 1;".to_owned()],
        )]);
        let stored = stored_edits(&[edit()], &scripts, &lines, ORIGIN).unwrap();
        let part = stored.scripts[0].part.clone();
        let kept = KeptEdits {
            origin: ORIGIN.to_owned(),
            stored: Some(serde_json::to_string(&stored).unwrap()),
            builts: vec![(part, built())],
        };
        let written = WrittenParts::default();
        write_kept(folder.path(), &kept, &written).unwrap();

        let restored = read_kept(folder.path(), ORIGIN).unwrap().unwrap();
        assert_eq!(restored.stored, stored);
        assert_eq!(restored.builts[0].2.lines, built().lines);
        assert_eq!(restored.builts[0].2.mappings, built().mappings);
    }

    #[test]
    fn forgets_an_origin_and_its_parts() {
        let folder = tempfile::tempdir().unwrap();
        let part = part_name(ORIGIN, SCRIPT_URL);
        let written = WrittenParts::default();
        let kept = KeptEdits {
            origin: ORIGIN.to_owned(),
            stored: Some("{}".to_owned()),
            builts: vec![(part.clone(), built())],
        };
        write_kept(folder.path(), &kept, &written).unwrap();
        let forgotten = KeptEdits {
            stored: None,
            builts: Vec::new(),
            ..kept
        };
        write_kept(folder.path(), &forgotten, &written).unwrap();

        assert!(read_kept(folder.path(), ORIGIN).unwrap().is_none());
        assert!(edit_store::read_part(folder.path(), &part_file(&part, "script")).is_err());
    }

    #[test]
    fn leaves_other_versions_alone() {
        assert!(
            parsed_stored_edits(r#"{"version":1,"edits":[]}"#)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn reports_a_damaged_file() {
        assert!(parsed_stored_edits("not json").is_err());
    }

    #[test]
    fn leaves_out_an_edit_written_by_hand_wrong() {
        let region = r#"{"startLine":0,"startColumn":0,"endLine":0,"endColumn":1}"#;
        let edit = |compiled: &str| {
            format!(
                r#"{{"sourceUrl":"a","scriptUrl":"b","firstLine":0,"compiledLines":{compiled},"savedLines":[],"text":"x","region":{region}}}"#
            )
        };
        let text = format!(
            r#"{{"version":{STORED_VERSION},"edits":[{},{}],"scripts":[],"sourceLines":[]}}"#,
            edit("[]"),
            edit(r#"["y"]"#)
        );

        let stored = parsed_stored_edits(&text).unwrap().unwrap();
        assert_eq!(stored.edits.len(), 1);
    }

    #[test]
    fn stores_nothing_without_a_built_script() {
        assert!(stored_edits(&[edit()], &HashMap::new(), &HashMap::new(), ORIGIN).is_none());
    }
}
