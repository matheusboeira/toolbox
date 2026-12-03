import { pathOf, type Source } from './scripts.ts';

const IDENTIFIER_CHARACTER = /[\w$]/;

const MODIFIERS =
  '(?:(?:export|default|declare|public|private|protected|readonly|static|override|abstract|async|get|set)\\s+)*';

/**
 * How far an import's `from` may sit below the line that names the import, in a long multi-line import.
 */
const MAX_IMPORT_LINES = 40;

const SCRIPT_EXTENSION = /\.(?:[cm]?[jt]sx?)$/;

const ALIAS_PREFIX = /^(?:@|~)\//;

/**
 * `owner` is the name before a dot (`this` in `this.save`), undefined for a bare name.
 */
export type Word = { name: string; owner: string | undefined };

export type Definition = { url: string; line: number };

/**
 * `column` is a caret position, which lands after a character when the pointer is on its right half; `end` is
 * exclusive.
 */
export function wordSpan(text: string, column: number): { start: number; end: number } | undefined {
  const at = IDENTIFIER_CHARACTER.test(text.charAt(column)) ? column : column - 1;
  if (at < 0 || !IDENTIFIER_CHARACTER.test(text.charAt(at))) return undefined;

  return { start: text.slice(0, at + 1).search(/[\w$]+$/), end: at + text.slice(at).search(/[^\w$]|$/) };
}

export function wordAt(text: string, column: number): Word | undefined {
  const span = wordSpan(text, column);
  if (span === undefined) return undefined;

  const owner = /([\w$]+)\??\.$/.exec(text.slice(0, span.start))?.[1];

  return { name: text.slice(span.start, span.end), owner };
}

const escaped = (name: string): string => name.replaceAll('$', '\\$');

/**
 * shortcut: declarations are found by their shape on one line, not by parsing, so a name declared twice resolves to
 * the nearest declaration above the click, which is usually the right scope; parse with TypeScript if that misleads.
 */
function declarationPatterns(name: string): RegExp[] {
  const word = `(?<![\\w$])${escaped(name)}(?![\\w$])`;

  return [
    new RegExp(`\\b(?:function\\*?|class|interface|type|enum|namespace)\\s+${word}`),
    new RegExp(`\\b(?:const|let|var)\\s+${word}`),
    new RegExp(`\\b(?:const|let|var)\\s*[{[][^=]*${word}`),
    new RegExp(`^\\s*import\\b.*${word}`),
    new RegExp(`^\\s*${MODIFIERS}\\*?${word}\\s*(?:<[^>]*>)?\\(.*\\)\\s*(?::\\s*[^={;]+)?\\{\\s*$`),
    new RegExp(`^\\s*${MODIFIERS}${word}\\s*[?!]?\\s*(?::|=(?![=>]))`),
  ];
}

/**
 * Parameters count only in the part of a line that declares them: before `=>`, or a function's own header.
 */
function isParameter(text: string, name: string): boolean {
  const word = `(?<![\\w$])${escaped(name)}(?![\\w$])`;
  const header = text.includes('=>') ? text.slice(0, text.indexOf('=>')) : text;
  const isHeader =
    text.includes('=>') || /\bfunction\b|\bconstructor\s*\(/.test(text) || /\)\s*(?::\s*[^={;]+)?\{\s*$/.test(text);

  return (
    isHeader &&
    (new RegExp(`[(,]\\s*${MODIFIERS}${word}\\s*\\??\\s*[:,)=]`).test(header) ||
      new RegExp(`${word}\\s*$`).test(header.trimEnd()))
  );
}

function isDeclaration(lines: readonly string[], line: number, name: string): boolean {
  const text = lines[line] ?? '';
  const isImportMember = new RegExp(`^\\s*${escaped(name)}\\s*,?\\s*$`).test(text);

  return (
    declarationPatterns(name).some((pattern) => pattern.test(text)) ||
    isParameter(text, name) ||
    (isImportMember && importSpecifier(lines, line) !== undefined)
  );
}

/**
 * The nearest declaration at or above `fromLine`, or else the first one below it.
 */
export function declarationLine(lines: readonly string[], name: string, fromLine: number): number | undefined {
  const found = lines.flatMap((_, line) => (isDeclaration(lines, line, name) ? [line] : []));

  return found.findLast((line) => line <= fromLine) ?? found.find((line) => line > fromLine);
}

/**
 * The module an import statement covering `line` reads from, or undefined when the line is not in an import.
 */
export function importSpecifier(lines: readonly string[], line: number): string | undefined {
  const start = lines.slice(0, line + 1).findLastIndex((text) => /^\s*import\b/.test(text));
  if (start < 0 || lines.slice(start, line).some((text) => /\bfrom\s*['"]|;/.test(text))) return undefined;

  for (const text of lines.slice(line, start + MAX_IMPORT_LINES)) {
    const specifier = /\bfrom\s*['"]([^'"]+)['"]/.exec(text)?.[1];
    if (specifier !== undefined) return specifier;
  }
  return undefined;
}

const withoutExtension = (path: string): string => path.replace(SCRIPT_EXTENSION, '');

/**
 * Relative imports resolve against the importing file; an alias (`@/pages/x`) or bare path matches any loaded file
 * whose path ends the same way, so `node_modules` packages, never loaded as sources, stay unresolved.
 */
export function moduleUrl(fromUrl: string, specifier: string, urls: Iterable<string>): string | undefined {
  const isRelative = specifier.startsWith('.');
  const wanted = isRelative
    ? withoutExtension(pathOf(new URL(specifier, fromUrl).href))
    : `/${withoutExtension(specifier.replace(ALIAS_PREFIX, ''))}`;
  const matches = (path: string) =>
    isRelative
      ? path === wanted || path === `${wanted}/index`
      : path.endsWith(wanted) || path.endsWith(`${wanted}/index`);

  return [...urls].find((url) => matches(withoutExtension(pathOf(url))));
}

/**
 * A name imported from a loaded file leads into that file; a member of anything but `this` is left alone, since
 * which object it belongs to needs types.
 */
export function definitionOf(
  sources: ReadonlyMap<string, Source>,
  url: string,
  line: number,
  word: Word,
): Definition | undefined {
  const source = sources.get(url);
  if (source === undefined || (word.owner !== undefined && word.owner !== 'this')) return undefined;

  const found = declarationLine(source.lines, word.name, line);
  if (found === undefined) return undefined;

  const specifier = importSpecifier(source.lines, found);
  const imported = specifier === undefined ? undefined : moduleUrl(url, specifier, sources.keys());
  const exported =
    imported === undefined ? undefined : declarationLine(sources.get(imported)?.lines ?? [], word.name, 0);

  return imported !== undefined && exported !== undefined ? { url: imported, line: exported } : { url, line: found };
}
