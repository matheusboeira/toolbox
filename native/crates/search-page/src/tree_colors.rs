use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Once, OnceLock, PoisonError},
};

use gpui_component::highlighter::{LanguageConfig, LanguageRegistry};
use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator as _, Tree};

use crate::{
    kind::extension_of,
    syntax::{LineColors, SyntaxKind},
};

static TSX_HIGHLIGHTS: Once = Once::new();
/// Compiling a highlight query takes tens of milliseconds, so each language's is compiled once and shared by the
/// threads that color files.
static QUERIES: OnceLock<Mutex<HashMap<&'static str, Arc<Query>>>> = OnceLock::new();
const JSX_HIGHLIGHTS: &str = "(jsx_opening_element name: (_) @tag)
(jsx_closing_element name: (_) @tag)
(jsx_self_closing_element name: (_) @tag)
(jsx_attribute (property_identifier) @attribute)
";

/// Extensions with a grammar gpui-component ships, by the name its registry knows it.
const TREE_LANGUAGES: &[(&str, &str)] = &[
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "tsx"),
    ("json", "json"),
];

/// `syntax-colors.ts`'s capture names onto its color groups. A name without an entry falls back to its parent
/// (`function.method` to `function`).
const CAPTURE_KINDS: &[(&str, SyntaxKind)] = &[
    ("comment", SyntaxKind::Comment),
    ("keyword", SyntaxKind::Keyword),
    ("operator", SyntaxKind::Keyword),
    ("punctuation.special", SyntaxKind::Keyword),
    ("string", SyntaxKind::String),
    ("markup.raw", SyntaxKind::String),
    ("markup.link", SyntaxKind::String),
    ("string.escape", SyntaxKind::Constant),
    ("escape", SyntaxKind::Constant),
    ("string.special.symbol", SyntaxKind::Constant),
    ("string.special.key", SyntaxKind::Tag),
    ("number", SyntaxKind::Constant),
    ("boolean", SyntaxKind::Constant),
    ("constant", SyntaxKind::Constant),
    ("property", SyntaxKind::Constant),
    ("attribute", SyntaxKind::Constant),
    ("markup.heading", SyntaxKind::Constant),
    ("variable.builtin", SyntaxKind::Type),
    ("function", SyntaxKind::Function),
    ("constructor", SyntaxKind::Function),
    ("type", SyntaxKind::Type),
    ("tag", SyntaxKind::Tag),
    ("tag.error", SyntaxKind::Invalid),
    ("error", SyntaxKind::Invalid),
];

/// The colors of every line, or `None` for a file no tree-sitter grammar covers. A line may hold `\n` (an edit's
/// added lines): its ranges stay in bytes of that line.
pub fn tree_colors(file_name: &str, lines: &[String]) -> Option<Vec<LineColors>> {
    register_tsx_highlights();
    let extension = extension_of(file_name);
    let &(_, name) = TREE_LANGUAGES
        .iter()
        .find(|(known, _)| *known == extension)?;
    let config = LanguageRegistry::singleton().language(name)?;
    let language = config.language?;
    let query = highlight_query(name, &language, &config.highlights)?;
    let mut parser = Parser::new();
    parser.set_language(&language).ok()?;
    let text = lines.join("\n");
    let tree = parser.parse(&text, None)?;
    let kinds = paint(&text, &query, &tree);
    Some(line_runs(lines, &kinds))
}

/// gpui-component's TSX grammar ships TypeScript's type-only query, which leaves keywords, strings and calls
/// uncolored: this pairs the TSX grammar with the full TypeScript query, plus JSX tags, once.
pub fn register_tsx_highlights() {
    TSX_HIGHLIGHTS.call_once(|| {
        let registry = LanguageRegistry::singleton();
        let (Some(typescript), Some(tsx)) =
            (registry.language("typescript"), registry.language("tsx"))
        else {
            return;
        };
        registry.register(
            "tsx",
            &LanguageConfig {
                highlights: format!("{JSX_HIGHLIGHTS}{}", typescript.highlights).into(),
                ..tsx
            },
        );
    });
}

fn highlight_query(
    name: &'static str,
    language: &Language,
    highlights: &str,
) -> Option<Arc<Query>> {
    let mut queries = QUERIES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(query) = queries.get(name) {
        return Some(query.clone());
    }
    let query = Arc::new(Query::new(language, highlights).ok()?);
    queries.insert(name, query.clone());
    Some(query)
}

fn capture_kind(name: &str) -> Option<SyntaxKind> {
    let mut prefix = name;
    loop {
        if let Some((_, kind)) = CAPTURE_KINDS.iter().find(|(known, _)| *known == prefix) {
            return Some(*kind);
        }
        prefix = prefix.rsplit_once('.')?.0;
    }
}

/// Captures come ordered by where they start, so an inner node paints over the outer one around it. Two colored
/// patterns on the same node keep the first, and a capture without a color is skipped, as tree-sitter's own
/// highlighter does: the queries rely on it (`(identifier) @variable` comes before the patterns that name functions).
fn paint(text: &str, query: &Query, tree: &Tree) -> Vec<Option<SyntaxKind>> {
    let mut kinds = vec![None; text.len()];
    let names = query.capture_names();
    let mut previous = None;
    let mut cursor = QueryCursor::new();
    let mut captures = cursor.captures(query, tree.root_node(), text.as_bytes());
    while let Some((found, index)) = captures.next() {
        let capture = found.captures[*index];
        let Some(kind) = capture_kind(names[capture.index as usize]) else {
            continue;
        };
        let range = capture.node.byte_range();
        if previous.as_ref() == Some(&range) {
            continue;
        }
        kinds[range.clone()].fill(Some(kind));
        previous = Some(range);
    }
    kinds
}

/// `kinds` covers the lines joined by `\n`.
fn line_runs(lines: &[String], kinds: &[Option<SyntaxKind>]) -> Vec<LineColors> {
    let mut start = 0;
    lines
        .iter()
        .map(|line| {
            let runs = runs_of(&kinds[start..start + line.len()]);
            start += line.len() + 1;
            runs
        })
        .collect()
}

fn runs_of(kinds: &[Option<SyntaxKind>]) -> LineColors {
    let mut runs = LineColors::new();
    for (index, kind) in kinds.iter().enumerate() {
        let Some(kind) = *kind else {
            continue;
        };
        match runs.last_mut() {
            Some((range, last)) if *last == kind && range.end == index => range.end = index + 1,
            _ => runs.push((index..index + 1, kind)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored<'a>(file_name: &str, line: &'a str) -> Vec<(&'a str, SyntaxKind)> {
        let colors = tree_colors(file_name, &[line.to_owned()]).expect("a grammar for the file");
        colors[0]
            .iter()
            .map(|(range, kind)| (&line[range.clone()], *kind))
            .collect()
    }

    #[test]
    fn colors_typescript_by_capture_name() {
        let colored = colored("routes.ts", "export const path = '/w' // home");

        assert!(
            colored.contains(&("export", SyntaxKind::Keyword)),
            "{colored:?}"
        );
        assert!(
            colored.contains(&("'/w'", SyntaxKind::String)),
            "{colored:?}"
        );
        assert!(
            colored.contains(&("// home", SyntaxKind::Comment)),
            "{colored:?}"
        );
    }

    #[test]
    fn keeps_each_line_in_its_own_bytes() {
        let lines = ["const a = 1".to_owned(), "let b = 'x'".to_owned()];
        let colors = tree_colors("main.js", &lines).expect("a grammar for JavaScript");

        assert_eq!(colors.len(), 2);
        assert!(
            colors[1].contains(&(0..3, SyntaxKind::Keyword)),
            "{:?}",
            colors[1]
        );
        assert!(
            colors[1].contains(&(8..11, SyntaxKind::String)),
            "{:?}",
            colors[1]
        );
    }

    #[test]
    fn colors_tsx_keywords_and_jsx_tags() {
        let colored = colored("App.tsx", "const name = <App title='toolbox' />;");

        assert!(
            colored.contains(&("const", SyntaxKind::Keyword)),
            "{colored:?}"
        );
        assert!(
            colored.contains(&("'toolbox'", SyntaxKind::String)),
            "{colored:?}"
        );
        assert!(colored.contains(&("App", SyntaxKind::Tag)), "{colored:?}");
    }

    #[test]
    fn compiles_each_language_query_once() {
        tree_colors("a.ts", &["let a = 1".to_owned()]);
        let queries = QUERIES.get().expect("a query compiled");
        let first = queries.lock().expect("the lock")["typescript"].clone();
        tree_colors("b.mts", &["let b = 2".to_owned()]);

        assert!(Arc::ptr_eq(
            &first,
            &queries.lock().expect("the lock")["typescript"]
        ));
    }

    #[test]
    fn leaves_files_without_a_tree_sitter_grammar_to_the_caller() {
        assert!(tree_colors("main.rs", &["fn main() {}".to_owned()]).is_none());
    }
}
