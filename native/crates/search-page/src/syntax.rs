use std::{collections::HashMap, ops::Range, sync::LazyLock};

use gpui::Hsla;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};
use toolbox_theme::SyntaxPalette;

use crate::kind::extension_of;

/// shortcut: TextMate grammars matched by regex for every language, as the web UI's Shiki fallback does, where the
/// web UI uses tree-sitter for its main languages. Move a language to tree-sitter when its colors read wrong here.
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// The web UI's `MAX_TEXTMATE_LINES`: past it, the lines keep the text color.
pub const MAX_COLORED_LINES: usize = 15_000;

/// Extensions the grammars do not list, spelled as one they do, as `syntax-language.ts` maps them.
const EXTENSION_ALIASES: &[(&str, &str)] = &[
    ("dpr", "pas"),
    ("dpk", "pas"),
    ("inc", "pas"),
    ("lpr", "pas"),
    ("pp", "pas"),
    ("dproj", "xml"),
    ("groupproj", "xml"),
    ("csproj", "xml"),
    ("psm1", "ps1"),
    ("psd1", "ps1"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxKind {
    Comment,
    Keyword,
    String,
    Constant,
    Function,
    Type,
    Tag,
    Invalid,
}

/// TextMate scope prefixes onto `syntax-colors.ts`'s groups: the first prefix a scope starts with wins, so a longer
/// prefix comes before a shorter one it starts with.
const SCOPE_KINDS: &[(&str, SyntaxKind)] = &[
    ("comment", SyntaxKind::Comment),
    ("punctuation.definition.comment", SyntaxKind::Comment),
    ("invalid", SyntaxKind::Invalid),
    ("constant.character.escape", SyntaxKind::Constant),
    ("string.regexp", SyntaxKind::Constant),
    ("punctuation.definition.string", SyntaxKind::String),
    ("string", SyntaxKind::String),
    ("constant", SyntaxKind::Constant),
    ("support.constant", SyntaxKind::Constant),
    ("variable.language", SyntaxKind::Constant),
    ("entity.other.attribute-name", SyntaxKind::Constant),
    ("support.type.property-name", SyntaxKind::Constant),
    ("meta.object-literal.key", SyntaxKind::Constant),
    ("entity.name.tag", SyntaxKind::Tag),
    ("entity.name.function", SyntaxKind::Function),
    ("support.function", SyntaxKind::Function),
    ("entity.name", SyntaxKind::Type),
    ("entity.other.inherited-class", SyntaxKind::Type),
    ("support.type", SyntaxKind::Type),
    ("support.class", SyntaxKind::Type),
    ("keyword", SyntaxKind::Keyword),
    ("storage", SyntaxKind::Keyword),
];

/// The colored runs of one line, in bytes of the line.
pub type LineColors = Vec<(Range<usize>, SyntaxKind)>;

impl SyntaxKind {
    pub fn color(self, palette: &SyntaxPalette) -> Hsla {
        match self {
            Self::Comment => palette.comment,
            Self::Keyword => palette.keyword,
            Self::String => palette.string,
            Self::Constant => palette.constant,
            Self::Function => palette.function,
            Self::Type => palette.type_name,
            Self::Tag => palette.tag,
            Self::Invalid => palette.invalid,
        }
    }
}

pub fn syntax_for(file_name: &str) -> Option<&'static SyntaxReference> {
    let extension = extension_of(file_name);
    let alias = EXTENSION_ALIASES
        .iter()
        .find(|(from, _)| *from == extension)
        .map_or(extension.as_str(), |(_, to)| to);

    SYNTAXES
        .find_syntax_by_extension(alias)
        .filter(|syntax| syntax.name != "Plain Text")
}

/// Colors the first `MAX_COLORED_LINES` lines; a line the grammar fails on, and every one after it, stays plain.
pub fn color_lines(syntax: &SyntaxReference, lines: &[String]) -> Vec<LineColors> {
    let mut parser = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut kinds = HashMap::<Scope, Option<SyntaxKind>>::new();
    let mut colored = Vec::with_capacity(lines.len().min(MAX_COLORED_LINES));

    for line in lines.iter().take(MAX_COLORED_LINES) {
        let Ok(operations) = parser.parse_line(&format!("{line}\n"), &SYNTAXES) else {
            break;
        };
        let mut runs = LineColors::new();
        let mut start = 0;
        for (offset, operation) in operations {
            push_run(
                &mut runs,
                start..offset.min(line.len()),
                kind_of(&stack, &mut kinds),
            );
            start = offset.min(line.len());
            if stack.apply(&operation).is_err() {
                break;
            }
        }
        push_run(&mut runs, start..line.len(), kind_of(&stack, &mut kinds));
        colored.push(runs);
    }

    colored
}

fn kind_of(
    stack: &ScopeStack,
    kinds: &mut HashMap<Scope, Option<SyntaxKind>>,
) -> Option<SyntaxKind> {
    stack.as_slice().iter().rev().find_map(|scope| {
        *kinds.entry(*scope).or_insert_with(|| {
            let name = scope.build_string();
            SCOPE_KINDS
                .iter()
                .find(|(prefix, _)| name.starts_with(prefix))
                .map(|(_, kind)| *kind)
        })
    })
}

/// Joins a run to the one before when they share a color, and drops plain or empty runs.
fn push_run(runs: &mut LineColors, range: Range<usize>, kind: Option<SyntaxKind>) {
    let Some(kind) = kind.filter(|_| !range.is_empty()) else {
        return;
    };
    match runs.last_mut() {
        Some((last, last_kind)) if *last_kind == kind && last.end == range.start => {
            last.end = range.end
        }
        _ => runs.push((range, kind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds_of(file_name: &str, line: &str) -> Vec<(String, SyntaxKind)> {
        let syntax = syntax_for(file_name).expect("a grammar for the file");
        let colored = color_lines(syntax, &[line.to_owned()]);

        colored[0]
            .iter()
            .map(|(range, kind)| (line[range.clone()].to_owned(), *kind))
            .collect()
    }

    #[test]
    fn colors_rust_keywords_strings_and_comments() {
        let kinds = kinds_of("main.rs", r#"let name = "Toolbox"; // greeting"#);

        assert!(kinds.contains(&("let".to_owned(), SyntaxKind::Keyword)));
        assert!(kinds.contains(&(r#""Toolbox""#.to_owned(), SyntaxKind::String)));
        assert!(kinds.contains(&("// greeting".to_owned(), SyntaxKind::Comment)));
    }

    #[test]
    fn colors_delphi_files_by_their_aliases() {
        let kinds = kinds_of("Project.dpr", "begin Application.Run; end.");

        assert!(
            kinds
                .iter()
                .any(|(text, kind)| text.contains("begin") && *kind == SyntaxKind::Keyword)
        );
    }

    #[test]
    fn leaves_unknown_files_uncolored() {
        assert!(syntax_for("notes.unknownext").is_none());
        assert!(syntax_for("README").is_none());
    }
}
