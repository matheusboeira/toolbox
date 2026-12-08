//! Puts one edited function into a compiled bundle in place of its compiled form, so a fix runs without rebuilding
//! the project. The names the function takes from outside it (imports, module constants, other functions) are
//! rewritten as the bundler wrote them, read through the source map from the places the original file uses them.

use std::{
    collections::HashMap,
    ops::Range,
    path::{Path, PathBuf},
};

use oxc::{
    allocator::Allocator,
    ast::{
        AstKind,
        ast::{ArrowFunctionBody, Expression, ImportDeclarationSpecifier},
    },
    codegen::{Codegen, CodegenOptions},
    parser::Parser,
    semantic::{AstNode, NodeId, Semantic, SemanticBuilder},
    span::{GetSpan, SourceType, Span},
    transformer::{TransformOptions, Transformer},
};

use serde::{Deserialize, Serialize};

use crate::line_edit::GeneratedRegion;
use crate::source_map::{Mapping, byte_at_utf16, decode_mappings, parse_source_map, utf16_length};

/// Past this many bytes before a mapped position, a compiled name cannot start: names and member chains are short.
const MAX_REFERENCE_BYTES: usize = 256;
const PATCH_CLASS: &str = "__ToolboxPatch";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchError {
    NoChange,
    OutsideFunction,
    NotInBundle,
    UnknownName(String),
    NameClash(String),
    Syntax(String),
}

/// The edited function's code and where it goes in the bundle.
#[derive(Debug)]
pub struct FunctionPatch {
    /// The bytes of the bundle the compiled function takes.
    pub replaced: Range<usize>,
    pub region: GeneratedRegion,
    pub code: String,
    pub mappings: Vec<PatchMapping>,
}

/// A position in a patch's code (line from its start, UTF-16 column) and the position in the edited file it came
/// from. Columns after a renamed name on the same line are off by the rename.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchMapping {
    pub line: u32,
    pub column: u32,
    pub original_line: u32,
    pub original_column: u32,
}

/// A source file as the source map holds it and as the user edited it.
pub struct SourceEdit<'a> {
    pub path: &'a str,
    pub original: &'a str,
    pub edited: &'a str,
}

/// A compiled script and its source map: `sources` and `contents` as the map lists them.
pub struct Bundle<'a> {
    pub code: &'a str,
    pub mappings: &'a [Mapping],
    pub sources: &'a [String],
    pub contents: &'a [Option<String>],
    pub source_index: usize,
}

#[derive(Clone, Debug)]
struct FunctionShape {
    /// The method definition for a method, so a replacement keeps its key.
    whole: Range<usize>,
    params: Range<usize>,
    body: Range<usize>,
    is_arrow: bool,
    is_method: bool,
    is_constructor: bool,
    has_expression_body: bool,
}

/// A use of a module-level name, with the member names read off it: `StatusPedido.Aprovado` is two segments.
struct FreeName {
    start: usize,
    segments: Vec<(String, usize)>,
}

struct SourceAnalysis {
    functions: Vec<FunctionShape>,
    names: Vec<FreeName>,
    declared: Vec<(String, usize)>,
    constants: Vec<(String, String)>,
    imports: Vec<Import>,
}

struct Import {
    local: String,
    imported: String,
    from: String,
}

struct CompiledAnalysis {
    functions: Vec<FunctionShape>,
    references: Vec<Range<usize>>,
}

struct Compiled<'a> {
    code: &'a str,
    lines: LineIndex<'a>,
    positions: HashMap<Position, Position>,
    analysis: CompiledAnalysis,
}

/// The edited function compiled to take the compiled one's place, parsed again to be sure it still is JavaScript.
// shortcut: the bundle is parsed on every call, keep its analysis per script if saving a file with many edited
// functions gets slow.
pub fn patch_function(edit: &SourceEdit, bundle: &Bundle) -> Result<FunctionPatch, PatchError> {
    let (original_changed, edited_changed) =
        changed_ranges(edit.original, edit.edited).ok_or(PatchError::NoChange)?;
    let source_type = SourceType::from_path(edit.path).unwrap_or_default();
    let original = analyze(edit.original, source_type, analyze_source)?;
    let edited = analyze(edit.edited, source_type, analyze_source)?;
    let original_function = editable_function(&original.functions, &original_changed)?;
    let edited_function = editable_function(&edited.functions, &edited_changed)?;
    let compiled = Compiled {
        code: bundle.code,
        lines: LineIndex::new(bundle.code),
        positions: generated_positions(bundle.mappings, bundle.source_index),
        analysis: analyze(bundle.code, SourceType::unambiguous(), analyze_compiled)?,
    };
    let target = compiled_function(original_function, edit.original, &compiled)?;
    let constants = known_constants(&original, bundle);
    let names = bundle_names(edit.original, &original, &compiled, constants);
    let renamed = renamed_function(edit.edited, edited_function, &edited, &names)?;
    let mut script = transpile(&renamed, edited_function.is_method, source_type, edit.path)?;
    let start = LineIndex::new(edit.edited).position(edited_function.whole.start);
    script.mappings = in_edited_file(script.mappings, start);
    let patch = spliced(&compiled, target, &script)?;
    analyze(
        &wrapped(&patch.code, target.is_method),
        SourceType::unambiguous(),
        |_| (),
    )?;
    Ok(patch)
}

/// The lines of the innermost function holding the whole lines `first..=last`, unless it is a constructor, which
/// `patch_function` refuses.
pub fn function_around(
    path: &str,
    text: &str,
    first: usize,
    last: usize,
) -> Option<(usize, usize)> {
    let source_type = SourceType::from_path(path).unwrap_or_default();
    let functions = analyze(text, source_type, function_shapes).ok()?;
    let lines = LineIndex::new(text);
    let start = *lines.starts.get(first)?;
    let end = lines
        .starts
        .get(last + 1)
        .map_or(text.len(), |next| next - 1);
    let function = editable_function(&functions, &(start..end)).ok()?;
    Some((
        lines.position(function.whole.start).0 as usize,
        lines.position(function.whole.end).0 as usize,
    ))
}

/// The function's code where JavaScript accepts it alone: a method inside a class.
fn wrapped(function: &str, is_method: bool) -> String {
    match is_method {
        true => format!("class {PATCH_CLASS} {{\n{function}\n}}"),
        false => format!("(\n{function}\n);"),
    }
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

fn contains(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// What differs between the two texts, in each: the common start and end are left out.
fn changed_ranges(original: &str, edited: &str) -> Option<(Range<usize>, Range<usize>)> {
    if original == edited {
        return None;
    }
    let prefix = original
        .char_indices()
        .zip(edited.chars())
        .find(|((_, left), right)| left != right)
        .map_or(original.len().min(edited.len()), |((index, _), _)| index);
    let suffix: usize = original[prefix..]
        .chars()
        .rev()
        .zip(edited[prefix..].chars().rev())
        .take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8())
        .sum();
    Some((
        prefix..original.len() - suffix,
        prefix..edited.len() - suffix,
    ))
}

fn analyze<R>(
    text: &str,
    source_type: SourceType,
    read: impl FnOnce(&Semantic) -> R,
) -> Result<R, PatchError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if let Some(error) = parsed.diagnostics.iter().next() {
        return Err(PatchError::Syntax(error.to_string()));
    }
    let built = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    Ok(read(&built.semantic))
}

fn analyze_source(semantic: &Semantic) -> SourceAnalysis {
    let scoping = semantic.scoping();
    SourceAnalysis {
        functions: function_shapes(semantic),
        names: free_names(semantic),
        declared: scoping
            .symbol_ids()
            .map(|symbol| {
                let span = scoping.symbol_span(symbol);
                (scoping.symbol_name(symbol).to_owned(), span.start as usize)
            })
            .collect(),
        constants: literal_constants(semantic),
        imports: imports(semantic),
    }
}

fn imports(semantic: &Semantic) -> Vec<Import> {
    let declarations = semantic
        .nodes()
        .iter()
        .filter_map(|node| match node.kind() {
            AstKind::ImportDeclaration(declaration) => Some(declaration),
            _ => None,
        });
    declarations
        .flat_map(|declaration| {
            let specifiers = declaration.specifiers.iter().flatten();
            specifiers.filter_map(|specifier| match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(specifier) => Some(Import {
                    local: specifier.local.name.to_string(),
                    imported: specifier.imported.name().to_string(),
                    from: declaration.source.value.as_str()?.to_owned(),
                }),
                _ => None,
            })
        })
        .collect()
}

/// The literal constants of the edited file and of the files it imports from, under the names the edited file
/// knows them by. Bundlers inline these, so no mapping leads to a name of their own.
fn known_constants(original: &SourceAnalysis, bundle: &Bundle) -> Vec<(String, String)> {
    let Some(importer) = bundle.sources.get(bundle.source_index) else {
        return original.constants.clone();
    };
    let mut constants = original.constants.clone();
    for import in &original.imports {
        let Some((path, content)) = imported_source(importer, &import.from, bundle) else {
            continue;
        };
        let source_type = SourceType::from_path(path).unwrap_or_default();
        let Ok(exported) = analyze(content, source_type, literal_constants) else {
            continue;
        };
        constants.extend(exported.into_iter().filter_map(|(key, value)| {
            let member = key.strip_prefix(import.imported.as_str())?;
            (member.is_empty() || member.starts_with('.'))
                .then(|| (format!("{}{member}", import.local), value))
        }));
    }
    constants
}

/// shortcut: only relative imports of files the source map holds, re-exports (`index.ts`) are not followed.
fn imported_source<'a>(
    importer: &str,
    specifier: &str,
    bundle: &'a Bundle,
) -> Option<(&'a str, &'a str)> {
    if !specifier.starts_with('.') {
        return None;
    }
    let folder = importer.rsplit_once('/').map_or("", |(folder, _)| folder);
    let wanted = normalized(&format!("{folder}/{specifier}"));
    let index = bundle.sources.iter().position(|source| {
        let without_extension = source
            .rsplit_once('.')
            .map_or(source.as_str(), |(stem, _)| stem);
        let found = normalized(without_extension);
        found == wanted || found == format!("{wanted}/index")
    })?;
    Some((
        &bundle.sources[index],
        bundle.contents.get(index)?.as_deref()?,
    ))
}

fn normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// Module constants and enum members with a literal value, which bundlers inline: `PREFIX` becomes `'id-'`.
// shortcut: enum members numbered implicitly are left out, count them if a bundle inlines those.
fn literal_constants(semantic: &Semantic) -> Vec<(String, String)> {
    let nodes = semantic.nodes();
    let text_of = |value: &Expression| semantic.source_text()[range(value.span())].to_owned();
    let mut constants = Vec::new();
    for node in nodes
        .iter()
        .filter(|node| node.scope_id() == semantic.scoping().root_scope_id())
    {
        match node.kind() {
            AstKind::VariableDeclarator(declarator) => {
                let is_const = matches!(nodes.parent_kind(node.id()), AstKind::VariableDeclaration(declaration) if declaration.kind.is_const());
                let name = declarator.id.get_binding_identifier();
                if let (true, Some(name), Some(value)) = (
                    is_const,
                    name,
                    declarator.init.as_ref().filter(|value| is_literal(value)),
                ) {
                    constants.push((name.name.to_string(), text_of(value)));
                }
            }
            AstKind::TSEnumDeclaration(declaration) => {
                for member in &declaration.body.members {
                    if let Some(value) = member
                        .initializer
                        .as_ref()
                        .filter(|value| is_literal(value))
                    {
                        constants.push((
                            format!(
                                "{}.{}",
                                declaration.id.name,
                                member.id.static_name().as_str().unwrap_or_default()
                            ),
                            text_of(value),
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    constants
}

fn is_literal(expression: &Expression) -> bool {
    match expression {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_) => true,
        Expression::TemplateLiteral(literal) => literal.is_no_substitution_template(),
        _ => false,
    }
}

fn analyze_compiled(semantic: &Semantic) -> CompiledAnalysis {
    let mut references: Vec<_> = semantic
        .nodes()
        .iter()
        .filter_map(|node| reference_span(node.kind()).map(range))
        .collect();
    references.sort_by_key(|reference| reference.start);
    CompiledAnalysis {
        functions: function_shapes(semantic),
        references,
    }
}

fn function_shapes(semantic: &Semantic) -> Vec<FunctionShape> {
    semantic
        .nodes()
        .iter()
        .filter_map(|node| shape_of(semantic, node))
        .collect()
}

fn shape_of(semantic: &Semantic, node: &AstNode) -> Option<FunctionShape> {
    match node.kind() {
        AstKind::Function(function) => {
            let body = function.body.as_ref()?;
            let method = match semantic.nodes().parent_kind(node.id()) {
                AstKind::MethodDefinition(method) => Some(method),
                _ => None,
            };
            Some(FunctionShape {
                whole: range(method.map_or(function.span, |method| method.span)),
                params: range(function.params.span),
                body: range(body.span),
                is_arrow: false,
                is_method: method.is_some(),
                is_constructor: method.is_some_and(|method| method.kind.is_constructor()),
                has_expression_body: false,
            })
        }
        AstKind::ArrowFunctionExpression(arrow) => Some(FunctionShape {
            whole: range(arrow.span),
            params: range(arrow.params.span),
            body: range(arrow.body.span()),
            is_arrow: true,
            is_method: false,
            is_constructor: false,
            has_expression_body: !matches!(arrow.body, ArrowFunctionBody::FunctionBody(_)),
        }),
        _ => None,
    }
}

/// The innermost function holding the whole change. A constructor is refused: bundlers move field initializers and
/// parameter properties into it, which the edit does not carry.
fn editable_function<'a>(
    functions: &'a [FunctionShape],
    changed: &Range<usize>,
) -> Result<&'a FunctionShape, PatchError> {
    functions
        .iter()
        .filter(|function| contains(&function.whole, changed))
        .min_by_key(|function| function.whole.len())
        .filter(|function| !function.is_constructor)
        .ok_or(PatchError::OutsideFunction)
}

fn free_names(semantic: &Semantic) -> Vec<FreeName> {
    let scoping = semantic.scoping();
    semantic
        .nodes()
        .iter()
        .filter_map(|node| {
            let AstKind::IdentifierReference(identifier) = node.kind() else {
                return None;
            };
            let reference = scoping.get_reference(identifier.reference_id());
            let symbol = reference.symbol_id()?;
            let is_module_level = scoping.symbol_scope_id(symbol) == scoping.root_scope_id();
            (reference.is_value() && is_module_level).then(|| {
                member_chain(
                    semantic,
                    node.id(),
                    identifier.name.as_str(),
                    identifier.span,
                )
            })
        })
        .collect()
}

fn member_chain(semantic: &Semantic, id: NodeId, name: &str, span: Span) -> FreeName {
    let nodes = semantic.nodes();
    let mut segments = vec![(name.to_owned(), span.end as usize)];
    let (mut current, mut current_span) = (id, span);
    while let AstKind::StaticMemberExpression(member) = nodes.parent_kind(current)
        && member.object.span() == current_span
        && !member.optional
    {
        segments.push((member.property.name.to_string(), member.span.end as usize));
        current = nodes.parent_id(current);
        current_span = member.span;
    }
    FreeName {
        start: span.start as usize,
        segments,
    }
}

/// What a bundler may have written for a module-level name: a name, a member chain (`_mod.name`), the indirect call
/// TypeScript and webpack write for imports (`(0, _mod.name)`) or the constant it inlined.
fn reference_span(kind: AstKind) -> Option<Span> {
    match kind {
        AstKind::IdentifierReference(identifier) => Some(identifier.span),
        AstKind::StaticMemberExpression(member) if is_name_chain(&member.object) => {
            Some(member.span)
        }
        AstKind::StringLiteral(literal) => Some(literal.span),
        AstKind::NumericLiteral(literal) => Some(literal.span),
        AstKind::BooleanLiteral(literal) => Some(literal.span),
        AstKind::TemplateLiteral(literal) if literal.is_no_substitution_template() => {
            Some(literal.span)
        }
        AstKind::ParenthesizedExpression(parenthesized)
            if is_indirect_call(&parenthesized.expression) =>
        {
            Some(parenthesized.span)
        }
        _ => None,
    }
}

fn is_name_chain(expression: &Expression) -> bool {
    match expression {
        Expression::Identifier(_) => true,
        Expression::StaticMemberExpression(member) => is_name_chain(&member.object),
        _ => false,
    }
}

fn is_indirect_call(expression: &Expression) -> bool {
    let Expression::SequenceExpression(sequence) = expression else {
        return false;
    };
    matches!(
        sequence.expressions.as_slice(),
        [Expression::NumericLiteral(_), callee] if is_name_chain(callee)
    )
}

type Position = (u32, u32);

/// Original line and UTF-16 column to the first generated position written for it.
fn generated_positions(mappings: &[Mapping], source_index: usize) -> HashMap<Position, Position> {
    let mut positions = HashMap::new();
    for mapping in mappings
        .iter()
        .filter(|mapping| mapping.source_index == source_index)
    {
        positions
            .entry((mapping.original_line, mapping.original_column))
            .or_insert((mapping.generated_line, mapping.generated_column));
    }
    positions
}

struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    fn new(text: &'a str) -> Self {
        let breaks = text.match_indices('\n').map(|(index, _)| index + 1);
        Self {
            text,
            starts: std::iter::once(0).chain(breaks).collect(),
        }
    }

    fn position(&self, offset: usize) -> Position {
        let line = self.starts.partition_point(|start| *start <= offset) - 1;
        let column = utf16_length(&self.text[self.starts[line]..offset]);
        (line as u32, column)
    }

    fn offset(&self, (line, column): Position) -> Option<usize> {
        let start = *self.starts.get(line as usize)?;
        let end = self
            .starts
            .get(line as usize + 1)
            .copied()
            .unwrap_or(self.text.len());
        Some(start + byte_at_utf16(&self.text[start..end], column))
    }
}

/// The compiled function holding what the original body's first mapped position became. Its start must come before
/// that position: a callback that opens the body starts right on it.
fn compiled_function<'a>(
    original: &FunctionShape,
    original_text: &str,
    compiled: &'a Compiled,
) -> Result<&'a FunctionShape, PatchError> {
    let lines = LineIndex::new(original_text);
    let body = (
        lines.position(original.body.start),
        lines.position(original.body.end),
    );
    let first = compiled
        .positions
        .iter()
        .filter(|(position, _)| body.0 <= **position && **position < body.1)
        .min_by_key(|(position, _)| **position)
        .map(|(_, generated)| *generated)
        .ok_or(PatchError::NotInBundle)?;
    let at = compiled
        .lines
        .offset(first)
        .ok_or(PatchError::NotInBundle)?;
    compiled
        .analysis
        .functions
        .iter()
        .filter(|function| function.whole.start < at && at < function.whole.end)
        .min_by_key(|function| function.whole.len())
        .ok_or(PatchError::NotInBundle)
}

/// What the bundle wrote for each module-level name the original file uses, keyed by the name and the members read
/// off it that the bundle did not keep (`StatusPedido.Aprovado` written as `status_1.StatusPedido.Aprovado` is keyed
/// `StatusPedido`). An inlined constant maps to no name of its own, so it is written as its value.
fn bundle_names(
    original_text: &str,
    original: &SourceAnalysis,
    compiled: &Compiled,
    constants: Vec<(String, String)>,
) -> HashMap<String, String> {
    let lines = LineIndex::new(original_text);
    let mut dictionary = HashMap::new();
    for name in &original.names {
        let written = compiled
            .positions
            .get(&lines.position(name.start))
            .and_then(|generated| compiled.lines.offset(*generated))
            .and_then(|at| reference_at(&compiled.analysis.references, at));
        if let Some(written) = written {
            let (key, value) = without_shared_members(&name.segments, &compiled.code[written]);
            dictionary.entry(key).or_insert(value);
        }
    }
    for (key, value) in constants {
        dictionary.entry(key).or_insert(value);
    }
    dictionary
}

/// The widest compiled name holding `at`: `_mod.name` rather than `_mod`.
fn reference_at(references: &[Range<usize>], at: usize) -> Option<Range<usize>> {
    let end = references.partition_point(|reference| reference.start <= at);
    references[..end]
        .iter()
        .rev()
        .take_while(|reference| reference.start + MAX_REFERENCE_BYTES >= at)
        .filter(|reference| at < reference.end)
        .max_by_key(|reference| reference.len())
        .cloned()
}

fn without_shared_members(segments: &[(String, usize)], compiled: &str) -> (String, String) {
    let mut kept = segments.len();
    let mut value = compiled;
    while kept > 1 {
        let Some(shorter) = value.strip_suffix(segments[kept - 1].0.as_str()) else {
            break;
        };
        let Some(shorter) = shorter.strip_suffix('.') else {
            break;
        };
        value = shorter;
        kept -= 1;
    }
    (key_of(&segments[..kept]), value.to_owned())
}

fn key_of(segments: &[(String, usize)]) -> String {
    segments
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

/// The edited function's text with each module-level name it uses written as the bundle wrote it.
fn renamed_function(
    edited_text: &str,
    function: &FunctionShape,
    edited: &SourceAnalysis,
    dictionary: &HashMap<String, String>,
) -> Result<String, PatchError> {
    let mut renames: Vec<(Range<usize>, &str)> = Vec::new();
    for name in edited
        .names
        .iter()
        .filter(|name| function.whole.contains(&name.start))
    {
        let (end, compiled) = (1..=name.segments.len())
            .rev()
            .find_map(|count| {
                let compiled = dictionary.get(&key_of(&name.segments[..count]))?;
                Some((name.segments[count - 1].1, compiled.as_str()))
            })
            .ok_or_else(|| PatchError::UnknownName(name.segments[0].0.clone()))?;
        refuse_clash(compiled, function, &edited.declared)?;
        renames.push((name.start..end, compiled));
    }
    renames.sort_by_key(|(span, _)| span.start);
    let mut text = String::new();
    let mut from = function.whole.start;
    for (span, compiled) in renames {
        text.push_str(&edited_text[from..span.start]);
        text.push_str(compiled);
        from = span.end;
    }
    text.push_str(&edited_text[from..function.whole.end]);
    Ok(text)
}

/// A minifier's short names can be the same as a local of the edited function, which would then hide them.
fn refuse_clash(
    compiled: &str,
    function: &FunctionShape,
    declared: &[(String, usize)],
) -> Result<(), PatchError> {
    let is_literal = compiled.starts_with(['\'', '"', '`'])
        || compiled.starts_with(|character: char| character.is_ascii_digit());
    if is_literal {
        return Ok(());
    }
    let root = compiled
        .split(|character: char| {
            !(character.is_alphanumeric() || character == '_' || character == '$')
        })
        .find(|token| token.starts_with(|character: char| !character.is_ascii_digit()))
        .unwrap_or_default();
    let is_hidden = declared
        .iter()
        .any(|(name, at)| name == root && function.whole.contains(at));
    match is_hidden {
        true => Err(PatchError::NameClash(root.to_owned())),
        false => Ok(()),
    }
}

/// Plain JavaScript of the function: TypeScript and JSX stripped, nothing else lowered (only the debugging browser
/// runs it). A method is parsed inside a class of its own.
fn transpile(
    function: &str,
    is_method: bool,
    source_type: SourceType,
    path: &str,
) -> Result<Transpiled, PatchError> {
    let wrapped = wrapped(function, is_method);
    let allocator = Allocator::default();
    let mut program = Parser::new(&allocator, &wrapped, source_type)
        .parse()
        .program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let transformed = Transformer::new(&allocator, Path::new(path), &TransformOptions::default())
        .build_with_scoping(scoping, &mut program);
    if let Some(error) = transformed.diagnostics.iter().next() {
        return Err(PatchError::Syntax(error.to_string()));
    }
    let options = CodegenOptions {
        source_map_path: Some(PathBuf::from(path)),
        ..CodegenOptions::default()
    };
    let printed = Codegen::new().with_options(options).build(&program);
    let mappings = printed
        .map
        .and_then(|map| parse_source_map(&map.to_json_string()))
        .map(|map| decode_mappings(&map.mappings))
        .unwrap_or_default();
    Ok(Transpiled {
        code: printed.code,
        mappings,
    })
}

/// Plain JavaScript and its mappings back to the text it was printed from.
struct Transpiled {
    code: String,
    mappings: Vec<Mapping>,
}

/// The wrapper takes the first line, and the function's own first line started at `start`'s column.
fn in_edited_file(mappings: Vec<Mapping>, start: Position) -> Vec<Mapping> {
    mappings
        .into_iter()
        .filter(|mapping| mapping.original_line > 0)
        .map(|mapping| {
            let line = mapping.original_line - 1;
            Mapping {
                original_line: start.0 + line,
                original_column: mapping.original_column + if line == 0 { start.1 } else { 0 },
                ..mapping
            }
        })
        .collect()
}

/// The compiled function's own start (its key, `function` and name, `async`) with the edited parameters and body,
/// in the compiled function's form: a method stays a method, an ES5 `function` stays one, an arrow stays an arrow.
fn spliced(
    compiled: &Compiled,
    target: &FunctionShape,
    script: &Transpiled,
) -> Result<FunctionPatch, PatchError> {
    let edited = analyze(&script.code, SourceType::mjs(), function_shapes)?
        .into_iter()
        .min_by_key(|function| function.whole.start)
        .ok_or(PatchError::OutsideFunction)?;
    let is_bare_param = !script.code[edited.params.clone()].starts_with('(');
    let mut patch = PatchText::default();
    patch.push(&compiled.code[target.whole.start..target.params.start]);
    patch.push(if is_bare_param { "(" } else { "" });
    patch.copy(&script.code, edited.params.clone());
    patch.push(if is_bare_param { ")" } else { "" });
    let (open, close) = match (target.is_arrow, edited.has_expression_body) {
        (true, _) => (" => ", ""),
        (false, true) => (" { return ", "; }"),
        (false, false) => (" ", ""),
    };
    patch.push(open);
    patch.copy(&script.code, edited.body.clone());
    patch.push(close);
    let (start, end) = (
        compiled.lines.position(target.whole.start),
        compiled.lines.position(target.whole.end),
    );
    Ok(FunctionPatch {
        replaced: target.whole.clone(),
        region: GeneratedRegion {
            start_line: start.0,
            start_column: start.1,
            end_line: end.0,
            end_column: end.1,
        },
        mappings: patch.mappings_of(script),
        code: patch.text,
    })
}

/// A patch's code built from pieces, some copied from the transpiled script, so its mappings can follow them.
#[derive(Default)]
struct PatchText {
    text: String,
    /// Where each copied stretch of the script starts in `text`.
    copied: Vec<(Range<usize>, usize)>,
}

impl PatchText {
    fn push(&mut self, piece: &str) {
        self.text.push_str(piece);
    }

    fn copy(&mut self, script: &str, stretch: Range<usize>) {
        self.copied.push((stretch.clone(), self.text.len()));
        self.text.push_str(&script[stretch]);
    }

    fn mappings_of(&self, script: &Transpiled) -> Vec<PatchMapping> {
        let (script_lines, lines) = (LineIndex::new(&script.code), LineIndex::new(&self.text));
        let mut mappings: Vec<PatchMapping> = script
            .mappings
            .iter()
            .filter_map(|mapping| {
                let at = script_lines.offset((mapping.generated_line, mapping.generated_column))?;
                let (stretch, start) = self
                    .copied
                    .iter()
                    .find(|(stretch, _)| stretch.contains(&at))?;
                let (line, column) = lines.position(start + at - stretch.start);
                Some(PatchMapping {
                    line,
                    column,
                    original_line: mapping.original_line,
                    original_column: mapping.original_column,
                })
            })
            .collect();
        mappings.sort_by_key(|mapping| (mapping.line, mapping.column));
        mappings
    }
}

#[cfg(test)]
mod tests {
    use rquickjs::{Context, Runtime};

    use super::*;
    use crate::source_map::{decode_mappings, parse_source_map};

    const DEV: (&str, &str) = (
        include_str!("../fixtures/function-patch/dist/dev.js"),
        include_str!("../fixtures/function-patch/dist/dev.js.map"),
    );
    const MINIFIED: (&str, &str) = (
        include_str!("../fixtures/function-patch/dist/min.js"),
        include_str!("../fixtures/function-patch/dist/min.js.map"),
    );
    const ES5_PEDIDO: (&str, &str) = (
        include_str!("../fixtures/function-patch/dist/es5/pedido.component.js"),
        include_str!("../fixtures/function-patch/dist/es5/pedido.component.js.map"),
    );
    const ES5_STATUS: &str = include_str!("../fixtures/function-patch/dist/es5/status.js");
    const PEDIDO_RUN: &str = "(() => {
        const component = new PedidoComponent({ get: () => ({ value: 'ab' }) });
        component.salvar();
        return component.status + '/' + component.ultimo;
    })()";

    fn patch(
        (code, map): (&str, &str),
        source: &str,
        edits: &[(&str, &str)],
    ) -> Result<String, PatchError> {
        let map = parse_source_map(map).unwrap();
        let source_index = map
            .sources
            .iter()
            .position(|path| path.ends_with(source))
            .unwrap();
        let original = map.sources_content[source_index].clone().unwrap();
        let mut edited = original.clone();
        for (from, to) in edits {
            assert!(edited.contains(from), "{from}");
            edited = edited.replacen(from, to, 1);
        }
        let mappings = decode_mappings(&map.mappings);
        let edit = SourceEdit {
            path: source,
            original: &original,
            edited: &edited,
        };
        let bundle = Bundle {
            code,
            mappings: &mappings,
            sources: &map.sources,
            contents: &map.sources_content,
            source_index,
        };
        let patch = patch_function(&edit, &bundle)?;
        Ok(format!(
            "{}{}{}",
            &code[..patch.replaced.start],
            patch.code,
            &code[patch.replaced.end..]
        ))
    }

    fn run(script: &str) -> String {
        let runtime = Runtime::new().unwrap();
        let context = Context::full(&runtime).unwrap();
        context.with(|ctx| ctx.eval::<String, _>(script).unwrap())
    }

    fn run_bundle(bundle: &str, expression: &str) -> String {
        run(&format!(
            "var window = {{}};\n{bundle}\nvar {{ Cart, discount, PedidoComponent }} = window.fixtures;\nString({expression})"
        ))
    }

    fn run_es5_pedido(bundle: &str) -> String {
        run(&format!(
            "var status = (function () {{ var exports = {{}};\n{ES5_STATUS}\nreturn exports; }})();
            var require = function () {{ return status; }}, exports = {{}};\n{bundle}\n{PEDIDO_RUN}"
        ))
    }

    const DOUBLE_TOTAL: (&str, &str) = (
        "sum += item.price * item.quantity;",
        "sum += item.price * item.quantity * 2;",
    );
    const LABEL: (&str, &str) = (
        "return PREFIX + id + ' ' + formatDate(new Date(0));",
        "return PREFIX + id + '!' + formatDate(new Date(0)).length;",
    );
    const STRICTER: (&str, &str) = ("if (nome.length > 0) {", "if (nome.length > 2) {");
    const UPPER: (&str, &str) = ("this.ultimo = value;", "this.ultimo = value.toUpperCase();");
    const TOTAL_RUN: &str = "(() => { const cart = new Cart(); cart.items = [{ price: 3, quantity: 2 }]; return cart.total(); })()";

    #[test]
    fn replaces_a_method_of_a_class_in_a_development_bundle() {
        let patched = patch(DEV, "cart.ts", &[DOUBLE_TOTAL]).unwrap();

        assert_eq!(run_bundle(DEV.0, TOTAL_RUN), "6");
        assert_eq!(run_bundle(&patched, TOTAL_RUN), "12");
    }

    #[test]
    fn writes_imports_and_inlined_constants_as_the_bundle_did() {
        for bundle in [DEV, MINIFIED] {
            let patched = patch(bundle, "cart.ts", &[LABEL]).unwrap();

            assert_eq!(run_bundle(&patched, "new Cart().label(7)"), "id-7!10");
        }
    }

    #[test]
    fn replaces_a_renamed_function_of_a_minified_bundle() {
        let patched = patch(
            MINIFIED,
            "cart.ts",
            &[("(value * percent) / 100", "(value * percent) / 50")],
        )
        .unwrap();

        assert_eq!(run_bundle(&patched, "discount(100, 10)"), "80");
        assert_eq!(run_bundle(&patched, TOTAL_RUN), "6");
    }

    #[test]
    fn keeps_this_and_the_imports_of_an_angular_like_component() {
        for bundle in [DEV, MINIFIED] {
            let patched = patch(bundle, "pedido.component.ts", &[STRICTER, UPPER]).unwrap();

            assert_eq!(run_bundle(&patched, PEDIDO_RUN), "aberto/AB");
        }
        let patched = patch(ES5_PEDIDO, "pedido.component.ts", &[STRICTER, UPPER]).unwrap();
        assert_eq!(run_es5_pedido(ES5_PEDIDO.0), "aprovado/ab");
        assert_eq!(run_es5_pedido(&patched), "aberto/AB");
    }

    #[test]
    fn refuses_a_name_the_bundle_never_wrote() {
        let uses_the_enum = (
            "const nome",
            "console.log(Object.keys(StatusPedido));\n    const nome",
        );

        let result = patch(DEV, "pedido.component.ts", &[uses_the_enum]);

        assert_eq!(
            result,
            Err(PatchError::UnknownName("StatusPedido".to_owned()))
        );
    }

    #[test]
    fn refuses_a_local_that_hides_a_minified_name() {
        let hides = (
            "return value - ",
            "const e = 1;\n  formatDate(new Date(e));\n  return value - ",
        );

        let result = patch(MINIFIED, "cart.ts", &[hides]);

        assert_eq!(result, Err(PatchError::NameClash("e".to_owned())));
    }

    #[test]
    fn refuses_edits_outside_a_function() {
        let outside = (
            "type Item = { price: number; quantity: number };",
            "type Item = { price: number };",
        );

        assert_eq!(
            patch(DEV, "cart.ts", &[outside]),
            Err(PatchError::OutsideFunction)
        );
        assert_eq!(patch(DEV, "cart.ts", &[]), Err(PatchError::NoChange));
    }
}
