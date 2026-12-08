//! An edit inside a function is served compiled: its stretch grows to the whole function, which `function_patch`
//! compiles in place of the bundle's, so code the bundler rewrote (TypeScript, renamed imports, minified names) takes
//! edits too.

use crate::{
    file_hunks::FileHunk,
    function_patch::{Bundle, PatchError, SourceEdit, function_around, patch_function},
    line_edit::{CompiledFunction, GeneratedRegion, LineRange},
    line_edits::BuiltScript,
    scripts::Source,
    source_map::parse_source_map,
    urls::path_of,
};

/// What a file's edits are compiled against: its script as built and the sources the script's map holds.
pub(crate) struct Recompiler<'a> {
    built: &'a BuiltScript,
    path: String,
    source_index: usize,
    sources: Vec<String>,
    contents: Vec<Option<String>>,
}

impl<'a> Recompiler<'a> {
    /// None for a script without a source map: its lines run as written.
    pub fn new(built: &'a BuiltScript, source: &Source) -> Option<Self> {
        let source_index = source.source_index?;
        let map = built.map_text.as_deref().and_then(parse_source_map);
        let (sources, contents) =
            map.map_or_else(Default::default, |map| (map.sources, map.sources_content));
        Some(Self {
            built,
            path: path_of(&source.url),
            source_index,
            sources,
            contents,
        })
    }

    /// Each stretch grown to the innermost function holding it, stretches of one function joined.
    pub fn function_hunks(&self, hunks: Vec<FileHunk>, built_lines: &[String]) -> Vec<FileHunk> {
        let text = built_lines.join("\n");
        let around = |range: LineRange| {
            function_around(&self.path, &text, range.first, range.last)
                .map_or(range, |(first, last)| LineRange { first, last })
        };
        let mut groups: Vec<(LineRange, Vec<FileHunk>)> = Vec::new();
        for hunk in hunks {
            let mut group = (around(hunk.range), vec![hunk]);
            while let Some(last) = groups.pop_if(|last| last.0.last >= group.0.first) {
                let joined = LineRange {
                    first: last.0.first.min(group.0.first),
                    last: last.0.last.max(group.0.last),
                };
                let mut hunks = last.1;
                hunks.extend(group.1);
                group = (around(joined), hunks);
            }
            groups.push(group);
        }
        groups
            .iter()
            .map(|(range, hunks)| widened(*range, hunks, built_lines))
            .collect()
    }

    /// The file as built with only `hunk` typed in, compiled into the bundle.
    pub fn recompiled(
        &self,
        hunk: &FileHunk,
        built_lines: &[String],
    ) -> Result<(GeneratedRegion, CompiledFunction), PatchError> {
        let original = built_lines.join("\n");
        let mut edited_lines = built_lines.to_vec();
        edited_lines.splice(hunk.range.first..=hunk.range.last, [hunk.text.clone()]);
        let edited = edited_lines.join("\n");
        let bundle = Bundle {
            code: &self.built.text,
            mappings: &self.built.mappings,
            sources: &self.sources,
            contents: &self.contents,
            source_index: self.source_index,
        };
        let edit = SourceEdit {
            path: &self.path,
            original: &original,
            edited: &edited,
        };
        let patch = patch_function(&edit, &bundle)?;
        let function = CompiledFunction {
            code: patch.code,
            mappings: patch.mappings,
        };
        Ok((patch.region, function))
    }
}

/// The lines of `range` as typed: the hunks' text, the built lines between them, which typing left as they were.
fn widened(range: LineRange, hunks: &[FileHunk], built_lines: &[String]) -> FileHunk {
    let mut lines: Vec<&str> = Vec::new();
    let mut next = range.first;
    for hunk in hunks {
        lines.extend(
            built_lines[next..hunk.range.first]
                .iter()
                .map(String::as_str),
        );
        lines.push(&hunk.text);
        next = hunk.range.last + 1;
    }
    lines.extend(built_lines[next..=range.last].iter().map(String::as_str));
    FileHunk {
        range,
        text: lines.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use rquickjs::{Context, Runtime};

    use super::*;
    use crate::{
        line_edits::{file_edit, restored_block},
        scripts::source_lines,
        served_script::served_script,
        source_map::decode_mappings,
    };

    const SCRIPT: &str = include_str!("../fixtures/function-patch/dist/dev.js");
    const MAP: &str = include_str!("../fixtures/function-patch/dist/dev.js.map");
    const SCRIPT_URL: &str = "http://localhost:5173/dev.js";
    const SUM_LINE: u32 = 10;

    fn fixture() -> (Source, BuiltScript) {
        let map = parse_source_map(MAP).unwrap();
        let index = map
            .sources
            .iter()
            .position(|path| path.ends_with("cart.ts"))
            .unwrap();
        let source = Source {
            url: "http://localhost:5173/src/cart.ts".to_owned(),
            script_id: "1".to_owned(),
            source_index: Some(index),
            lines: source_lines(map.sources_content[index].as_deref().unwrap()),
        };
        let mappings = decode_mappings(&map.mappings);
        let built = BuiltScript::new(SCRIPT.to_owned(), mappings, (None, Some(MAP.to_owned())));
        (source, built)
    }

    fn typed(source: &Source, edits: &[(&str, &str)]) -> String {
        edits
            .iter()
            .fold(source.lines.join("\n"), |text, (from, to)| {
                text.replacen(from, to, 1)
            })
    }

    fn total_of(script: &str) -> String {
        let runtime = Runtime::new().unwrap();
        let context = Context::full(&runtime).unwrap();
        let run = "const cart = new window.fixtures.Cart(); cart.items = [{ price: 3, quantity: 2 }]; String(cart.total())";
        context.with(|ctx| {
            ctx.eval::<String, _>(format!("var window = {{}};\n{script}\n{run}"))
                .unwrap()
        })
    }

    #[test]
    fn serves_an_edit_inside_a_method_compiled_and_mapped_to_its_line() {
        let (source, built) = fixture();
        let typed = typed(&source, &[("item.quantity;", "item.quantity * 2;")]);

        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], &typed).unwrap();

        let [edit] = edit.next.as_slice() else {
            panic!("one edit: {:?}", edit.next);
        };
        assert_eq!(edit.range(), LineRange { first: 7, last: 13 });
        assert!(edit.compiled.is_some());
        let served = served_script(&built.lines, &built.mappings, std::slice::from_ref(edit));
        assert_eq!(total_of(&served.text), "12");
        let lines: Vec<&str> = served.text.split('\n').collect();
        let sum = decode_mappings(&served.mappings)
            .into_iter()
            .find(|mapping| mapping.original_line == SUM_LINE)
            .unwrap();
        assert!(lines[sum.generated_line as usize].contains("* 2"));
    }

    #[test]
    fn joins_the_edits_of_one_function() {
        let (source, built) = fixture();
        let typed = typed(
            &source,
            &[
                ("let sum = 0;", "let sum = 1;"),
                ("return sum;", "return sum * 10;"),
            ],
        );

        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], &typed).unwrap();

        assert_eq!(edit.next.len(), 1);
        let served = served_script(&built.lines, &built.mappings, &edit.next);
        assert_eq!(total_of(&served.text), "70");
    }

    #[test]
    fn undoes_a_compiled_edit_back_to_the_original_code() {
        let (source, built) = fixture();
        let typed = typed(&source, &[("item.quantity;", "item.quantity * 2;")]);
        let edit = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], &typed).unwrap();

        let undone = restored_block(&edit.next, &source.url, SUM_LINE as usize).unwrap();

        assert!(undone.next.is_empty());
        assert_eq!(undone.shown[0].text, source.lines[7..=13].join("\n"));
        let served = served_script(&built.lines, &built.mappings, &undone.shown);
        assert_eq!(total_of(&served.text), "6");
    }

    #[test]
    fn says_why_a_function_was_refused() {
        let (source, built) = fixture();
        let typed = typed(&source, &[("return sum;", "return discount(sum, 10);")]);

        let refused = file_edit((&source, &built, SCRIPT_URL), &source.lines, &[], &typed)
            .err()
            .unwrap();

        assert_eq!(
            refused.reason,
            Some(PatchError::UnknownName("discount".to_owned()))
        );
    }
}
