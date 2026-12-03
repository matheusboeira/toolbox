import type { LineChange } from '@/api/debugger.ts';
import type { Source } from './scripts.ts';
import type { Mapping } from './source-map.ts';

/**
 * Columns on one line of the generated script, `end` exclusive.
 */
export type GeneratedSpan = { line: number; start: number; end: number };

/**
 * `span` is where the line's code sits now in the generated script. `compiledText` is the line the script was
 * built from, `savedText` the line on disk, which a save moves forward, `text` the line as edited.
 */
export type LineEdit = {
  sourceUrl: string;
  line: number;
  scriptUrl: string;
  span: GeneratedSpan;
  compiledText: string;
  savedText: string;
  text: string;
};

/**
 * Vite maps the end of an original line to column 0 of the generated line after it, which holds no code of it.
 */
function withoutLineEndMark(mappings: readonly Mapping[], indexes: readonly number[]): readonly number[] {
  const first = mappings[indexes[0] ?? -1];
  const last = mappings[indexes.at(-1) ?? -1];
  const isMark =
    indexes.length > 1 && last?.generatedColumn === 0 && last.generatedLine === (first?.generatedLine ?? 0) + 1;

  return isMark ? indexes.slice(0, -1) : indexes;
}

/**
 * The generated code of one original line, when it compiled to a single stretch of one generated line.
 */
export function generatedSpan(
  mappings: readonly Mapping[],
  sourceIndex: number,
  originalLine: number,
  generatedLines: readonly string[],
): GeneratedSpan | undefined {
  const indexes = withoutLineEndMark(
    mappings,
    mappings.flatMap((mapping, index) =>
      mapping.sourceIndex === sourceIndex && mapping.originalLine === originalLine ? [index] : [],
    ),
  );
  const firstIndex = indexes[0];
  const lastIndex = indexes.at(-1);
  if (firstIndex === undefined || lastIndex === undefined || lastIndex - firstIndex + 1 !== indexes.length) {
    return undefined;
  }

  const first = mappings[firstIndex];
  const last = mappings[lastIndex];
  const next = mappings[lastIndex + 1];
  if (first === undefined || last === undefined || first.generatedLine !== last.generatedLine) return undefined;

  const lineEnd = (generatedLines[first.generatedLine] ?? '').replace(/\r$/, '').length;
  const end = next?.generatedLine === first.generatedLine ? next.generatedColumn : lineEnd;

  return { line: first.generatedLine, start: first.generatedColumn, end };
}

const normalized = (code: string): string => code.replace(/\s+/g, ' ').trim().replace(/;$/, '');

/**
 * Only a line the compiler left as written can take an edit as written: renamed imports or lowered syntax can't.
 */
export const isVerbatim = (originalText: string, generatedText: string): boolean =>
  normalized(originalText) === normalized(generatedText);

export function spanText(generated: string, span: GeneratedSpan): string {
  return (generated.split('\n')[span.line] ?? '').slice(span.start, span.end);
}

/**
 * A semicolon the compiler added stays, so the next statement can't run into the edited one; so does the spacing after it.
 */
export function replaceSpan(generated: string, span: GeneratedSpan, text: string) {
  const lines = generated.split('\n');
  const current = (lines[span.line] ?? '').slice(span.start, span.end);
  const needsSemicolon = current.trimEnd().endsWith(';') && !text.trimEnd().endsWith(';');
  const trailingSpace = current.slice(current.trimEnd().length);
  const inserted = `${text.trim()}${needsSemicolon ? ';' : ''}${trailingSpace}`;
  const line = lines[span.line] ?? '';

  lines[span.line] = `${line.slice(0, span.start)}${inserted}${line.slice(span.end)}`;

  return { generated: lines.join('\n'), span: { ...span, end: span.start + inserted.length } };
}

/**
 * A reload brings the sources back as built, so the edits its scripts were served with are written over them.
 */
export function withEditedLines(sources: ReadonlyMap<string, Source>, lineEdits: Iterable<LineEdit>) {
  const next = new Map(sources);

  for (const lineEdit of lineEdits) {
    const source = next.get(lineEdit.sourceUrl);
    if (source !== undefined)
      next.set(source.url, { ...source, lines: source.lines.with(lineEdit.line, lineEdit.text) });
  }
  return next;
}

export function unsavedChanges(lineEdits: Iterable<LineEdit>, source: Source): LineChange[] {
  return [...lineEdits].flatMap((lineEdit) => {
    const text = source.lines[lineEdit.line];
    const isUnsaved = lineEdit.sourceUrl === source.url && text !== undefined && text !== lineEdit.savedText;

    return isUnsaved ? [{ line: lineEdit.line, expected: lineEdit.savedText, text }] : [];
  });
}
