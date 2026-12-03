import { describe, expect, it } from 'vitest';
import { editedFiles } from './edited-files.ts';
import type { LineEdit } from './line-edit.ts';

const edit = (sourceUrl: string, firstLine: number, compiledLines: string[], text: string): LineEdit => ({
  sourceUrl,
  scriptUrl: `${sourceUrl}.js`,
  firstLine,
  compiledLines,
  savedLines: compiledLines,
  text,
  region: { startLine: 0, startColumn: 0, endLine: 0, endColumn: 0 },
});

describe('editedFiles', () => {
  it('counts the changed lines of each file and finds the first one, sorted by path', () => {
    const edits = [
      edit('http://localhost/src/b.ts', 10, ['a', 'b', 'c'], 'a\nB\nC'),
      edit('http://localhost/src/a.ts', 4, ['x'], 'y'),
      edit('http://localhost/src/b.ts', 2, ['k'], 'K'),
    ];

    expect(editedFiles(edits)).toEqual([
      { url: 'http://localhost/src/a.ts', lineCount: 1, firstLine: 4 },
      { url: 'http://localhost/src/b.ts', lineCount: 3, firstLine: 2 },
    ]);
  });

  it('leaves out files typed back as built', () => {
    expect(editedFiles([edit('http://localhost/src/a.ts', 0, ['x'], 'x')])).toEqual([]);
  });
});
