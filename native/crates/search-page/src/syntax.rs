use std::{collections::HashMap, ops::Range, sync::LazyLock};

use gpui::Hsla;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};
use toolbox_theme::SyntaxPalette;

use crate::kind::extension_of;
pub use crate::tree_colors::{register_tsx_highlights, tree_colors};

/// shortcut: TextMate grammars matched by regex for the languages gpui-component ships no tree-sitter grammar for, as
/// the web UI's Shiki fallback does. Move a language to tree-sitter (`tree_colors.rs`) when it is slow or reads wrong.
static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// The web UI's `MAX_TEXTMATE_LINES`: past it, the lines keep the text color.
pub const MAX_COLORED_LINES: usize = 15_000;
/// A longer line (a minified bundle) keeps the text color: the grammar's regexes would take seconds over it.
pub const MAX_COLORED_LINE_BYTES: usize = 10_000;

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

/// A tree-sitter grammar colors every line, fast. A TextMate one colors the first `MAX_COLORED_LINES`, slowly.
pub fn colors_for(file_name: &str, lines: &[String]) -> Option<Vec<LineColors>> {
    tree_colors(file_name, lines)
        .or_else(|| syntax_for(file_name).map(|syntax| color_lines(syntax, lines)))
}

/// Colors the first `MAX_COLORED_LINES` lines; a line the grammar fails on, and every one after it, stays plain.
pub fn color_lines(syntax: &SyntaxReference, lines: &[String]) -> Vec<LineColors> {
    let end = lines.len().min(MAX_COLORED_LINES);
    LineColorer::new(syntax).color(&lines[..end])
}

/// Colors a file a piece at a time, carrying the grammar's state from one piece to the next.
pub struct LineColorer {
    parser: ParseState,
    stack: ScopeStack,
    kinds: HashMap<Scope, Option<SyntaxKind>>,
    is_broken: bool,
}

impl LineColorer {
    pub fn new(syntax: &SyntaxReference) -> Self {
        Self {
            parser: ParseState::new(syntax),
            stack: ScopeStack::new(),
            kinds: HashMap::new(),
            is_broken: false,
        }
    }

    /// The lines that follow the ones colored before. Once the grammar fails on a line, nothing more is colored.
    pub fn color(&mut self, lines: &[String]) -> Vec<LineColors> {
        let mut colored = Vec::with_capacity(lines.len());
        for line in lines {
            if self.is_broken {
                break;
            }
            colored.push(self.color_line(line));
        }
        colored
    }

    fn color_line(&mut self, line: &str) -> LineColors {
        if line.len() > MAX_COLORED_LINE_BYTES {
            return LineColors::new();
        }
        let Ok(operations) = self.parser.parse_line(&format!("{line}\n"), &SYNTAXES) else {
            self.is_broken = true;
            return LineColors::new();
        };
        let mut runs = LineColors::new();
        let mut start = 0;
        for (offset, operation) in operations {
            let kind = kind_of(&self.stack, &mut self.kinds);
            push_run(&mut runs, start..offset.min(line.len()), kind);
            start = offset.min(line.len());
            if self.stack.apply(&operation).is_err() {
                break;
            }
        }
        push_run(
            &mut runs,
            start..line.len(),
            kind_of(&self.stack, &mut self.kinds),
        );
        runs
    }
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
    fn colors_in_pieces_as_in_one_go() {
        let syntax = syntax_for("main.rs").expect("a grammar for Rust");
        let lines = [
            "/* a".to_owned(),
            "b */".to_owned(),
            "let x = 1;".to_owned(),
        ];
        let mut colorer = LineColorer::new(syntax);
        let mut pieces = colorer.color(&lines[..1]);
        pieces.extend(colorer.color(&lines[1..]));

        assert_eq!(pieces, color_lines(syntax, &lines));
        assert_eq!(pieces[1], [(0..4, SyntaxKind::Comment)]);
    }

    #[test]
    fn leaves_a_very_long_line_plain() {
        let syntax = syntax_for("main.rs").expect("a grammar for Rust");
        let line = "let x = 1;".repeat(MAX_COLORED_LINE_BYTES);

        assert!(color_lines(syntax, &[line])[0].is_empty());
    }

    #[test]
    fn leaves_unknown_files_uncolored() {
        assert!(syntax_for("notes.unknownext").is_none());
        assert!(syntax_for("README").is_none());
    }
}
