import { editedLineCount, editedRows, type LineEdit } from './line-edit.ts';
import { pathOf } from './scripts.ts';

/**
 * `firstLine` counts from 0: the first line that differs from the script as built.
 */
export type EditedFile = { url: string; lineCount: number; firstLine: number };

function firstChangedLine(edits: readonly LineEdit[]): number {
  const lines = edits.flatMap((edit) =>
    editedRows(edit).flatMap((row, index) => (row === edit.compiledLines[index] ? [] : [edit.firstLine + index])),
  );

  return Math.min(...lines);
}

/**
 * Files whose code differs from the build, saved or not, sorted by path.
 */
export function editedFiles(edits: Iterable<LineEdit>): EditedFile[] {
  const all = [...edits];
  const urls = [...new Set(all.map((edit) => edit.sourceUrl))];

  return urls
    .map((url) => {
      const own = all.filter((edit) => edit.sourceUrl === url);
      return { url, lineCount: editedLineCount(own, url), firstLine: firstChangedLine(own) };
    })
    .filter((file) => file.lineCount > 0)
    .sort((left, right) => pathOf(left.url).localeCompare(pathOf(right.url)));
}
