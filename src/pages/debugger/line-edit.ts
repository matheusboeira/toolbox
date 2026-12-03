import type { LineChange } from '@/api/debugger.ts';
import type { Source } from './scripts.ts';
import type { Mapping } from './source-map.ts';

/**
 * A stretch of a generated script: lines count from 0, `endColumn` is exclusive.
 */
export type GeneratedRegion = { startLine: number; startColumn: number; endLine: number; endColumn: number };

export type LineRange = { first: number; last: number };

/**
 * One edited stretch of original lines. `compiledLines` are the lines the script was built from and `savedLines`
 * the lines on disk, which a save moves forward (null once a save removed the line); `text` is the stretch as
 * edited, with any number of lines; `region` is where its code sits in the script as built.
 */
export type LineEdit = {
  sourceUrl: string;
  scriptUrl: string;
  firstLine: number;
  compiledLines: readonly string[];
  savedLines: readonly (string | null)[];
  text: string;
  region: GeneratedRegion;
};

export const editKey = (edit: LineEdit): string => `${edit.firstLine}@${edit.sourceUrl}`;

export const rangeOf = (edit: LineEdit): LineRange => ({
  first: edit.firstLine,
  last: edit.firstLine + edit.compiledLines.length - 1,
});

const overlaps = (edit: LineEdit, range: LineRange): boolean =>
  edit.firstLine <= range.last && rangeOf(edit).last >= range.first;

/**
 * The edit laid over its original lines, so the lines below keep their numbers: lines it added stay in its last
 * line, and lines it removed are null.
 */
export function editedRows(edit: LineEdit): (string | null)[] {
  const lines = edit.text.split('\n');
  const count = edit.compiledLines.length;

  if (lines.length <= count) return [...lines, ...Array<null>(count - lines.length).fill(null)];
  return [...lines.slice(0, count - 1), lines.slice(count - 1).join('\n')];
}

const changedRows = (edit: LineEdit): number[] =>
  editedRows(edit).flatMap((row, index) => (row === edit.savedLines[index] ? [] : [index]));

export const hasChanges = (edit: LineEdit): boolean => changedRows(edit).length > 0;

export const editAt = (edits: Iterable<LineEdit>, sourceUrl: string, line: number): LineEdit | undefined =>
  [...edits].find((edit) => edit.sourceUrl === sourceUrl && overlaps(edit, { first: line, last: line }));

export function isLineChanged(edits: Iterable<LineEdit>, sourceUrl: string, line: number): boolean {
  const edit = editAt(edits, sourceUrl, line);

  return edit !== undefined && changedRows(edit).includes(line - edit.firstLine);
}

/**
 * Edits do not overlap: a range that touches one grows to cover it, and the new edit replaces it.
 */
export function coveringRange(edits: Iterable<LineEdit>, sourceUrl: string, range: LineRange): LineRange {
  const touched = [...edits].filter((edit) => edit.sourceUrl === sourceUrl && overlaps(edit, range));
  const covering = touched.reduce(
    (current, edit) => ({
      first: Math.min(current.first, edit.firstLine),
      last: Math.max(current.last, rangeOf(edit).last),
    }),
    range,
  );

  return covering.first === range.first && covering.last === range.last
    ? range
    : coveringRange(edits, sourceUrl, covering);
}

/**
 * The range as the editor shows it: each edit inside it as typed, not as laid over its lines.
 */
export function rangeText(lines: readonly string[], edits: Iterable<LineEdit>, sourceUrl: string, range: LineRange) {
  const pieces: string[] = [];

  for (let line = range.first; line <= range.last; line += 1) {
    const edit = editAt(edits, sourceUrl, line);

    pieces.push(edit === undefined ? (lines[line] ?? '') : edit.text);
    if (edit !== undefined) line = rangeOf(edit).last;
  }
  return pieces.join('\n');
}

/**
 * The lines on disk for a range: those of the edits it replaces, the built ones elsewhere.
 */
export function savedLinesOf(
  edits: Iterable<LineEdit>,
  sourceUrl: string,
  range: LineRange,
  compiledLines: readonly string[],
): (string | null)[] {
  return compiledLines.map((compiled, index) => {
    const edit = editAt(edits, sourceUrl, range.first + index);

    return edit === undefined ? compiled : (edit.savedLines[range.first + index - edit.firstLine] ?? null);
  });
}

/**
 * Typed back as built and as on disk, an edit is gone: the script is as it was built.
 */
export const isSettled = (edit: LineEdit): boolean =>
  edit.text === edit.compiledLines.join('\n') &&
  edit.savedLines.every((line, index) => line === edit.compiledLines[index]);

export const withoutOverlapping = (edits: Iterable<LineEdit>, sourceUrl: string, range: LineRange): LineEdit[] =>
  [...edits].filter((edit) => edit.sourceUrl !== sourceUrl || !overlaps(edit, range));

/**
 * Vite maps the end of an original line to column 0 of the generated line after it, repeating the line's last
 * original position; that spot holds none of the line's code.
 */
function withoutLineEndMark(mappings: readonly Mapping[], indexes: readonly number[]): readonly number[] {
  const last = mappings[indexes.at(-1) ?? -1];
  const before = mappings[indexes.at(-2) ?? -1];
  const isMark =
    last !== undefined &&
    before !== undefined &&
    last.generatedColumn === 0 &&
    last.generatedLine > before.generatedLine &&
    last.originalLine === before.originalLine &&
    last.originalColumn === before.originalColumn;

  return isMark ? indexes.slice(0, -1) : indexes;
}

/**
 * The generated code of a range of original lines, when it compiled to one stretch that holds nothing else.
 */
export function generatedRegion(
  mappings: readonly Mapping[],
  sourceIndex: number,
  range: LineRange,
  generatedLines: readonly string[],
): GeneratedRegion | undefined {
  const indexes = withoutLineEndMark(
    mappings,
    mappings.flatMap((mapping, index) =>
      mapping.sourceIndex === sourceIndex && mapping.originalLine >= range.first && mapping.originalLine <= range.last
        ? [index]
        : [],
    ),
  );
  const firstIndex = indexes[0] ?? -1;
  const lastIndex = indexes.at(-1) ?? -1;
  const first = mappings[firstIndex];
  const last = mappings[lastIndex];
  if (first === undefined || last === undefined || lastIndex - firstIndex + 1 !== indexes.length) return undefined;

  const next = mappings[lastIndex + 1];
  const lineEnd = (generatedLines[last.generatedLine] ?? '').replace(/\r$/, '').length;
  const endColumn = next?.generatedLine === last.generatedLine ? next.generatedColumn : lineEnd;

  return { startLine: first.generatedLine, startColumn: first.generatedColumn, endLine: last.generatedLine, endColumn };
}

/**
 * A script without a source map runs its lines as written.
 */
export const wholeLines = (generatedLines: readonly string[], range: LineRange): GeneratedRegion => ({
  startLine: range.first,
  startColumn: 0,
  endLine: range.last,
  endColumn: (generatedLines[range.last] ?? '').replace(/\r$/, '').length,
});

export function regionText(generated: string, region: GeneratedRegion): string {
  const lines = generated.split('\n').slice(region.startLine, region.endLine + 1);
  const lastIndex = lines.length - 1;

  return lines
    .map((line, index) =>
      line.slice(index === 0 ? region.startColumn : 0, index === lastIndex ? region.endColumn : undefined),
    )
    .join('\n');
}

/**
 * Compilers drop blank and comment lines, add semicolons, drop trailing commas and swap quotes; none of that
 * changes what the code does.
 */
const normalized = (code: string): string =>
  code
    .split('\n')
    .filter((line) => !/^\s*(?:\/\/.*)?$/.test(line))
    .join(' ')
    .replaceAll("'", '"')
    .replaceAll(';', ' ')
    .replace(/,(\s*[)\]}])/g, '$1')
    .replace(/\s+/g, ' ')
    .trim();

/**
 * Only code the compiler left as written can take an edit as written: renamed imports or lowered syntax can't.
 */
export const isVerbatim = (originalText: string, generatedText: string): boolean =>
  normalized(originalText) === normalized(generatedText);

/**
 * A reload brings the sources back as built, so the edits its scripts were served with are written over them.
 */
export function withEditedLines(sources: ReadonlyMap<string, Source>, edits: Iterable<LineEdit>) {
  const next = new Map(sources);

  for (const edit of edits) {
    const source = next.get(edit.sourceUrl);
    const rows = editedRows(edit);
    const lines = source?.lines.map((line, index) => {
      const row = index - edit.firstLine;
      return row >= 0 && row < rows.length ? (rows[row] ?? '') : line;
    });

    if (source !== undefined && lines !== undefined) next.set(source.url, { ...source, lines });
  }
  return next;
}

export function unsavedChanges(edits: Iterable<LineEdit>, source: Source): LineChange[] {
  return [...edits]
    .filter((edit) => edit.sourceUrl === source.url)
    .flatMap((edit) => {
      const rows = editedRows(edit);

      return changedRows(edit).map((row) => ({
        line: edit.firstLine + row,
        expected: edit.savedLines[row] ?? '',
        text: rows[row] ?? null,
      }));
    });
}

/**
 * Lines that differ from the script as built, saved or not.
 */
export const editedLineCount = (edits: Iterable<LineEdit>, sourceUrl: string): number =>
  [...edits]
    .filter((edit) => edit.sourceUrl === sourceUrl)
    .flatMap((edit) => editedRows(edit).filter((row, index) => row !== edit.compiledLines[index])).length;
