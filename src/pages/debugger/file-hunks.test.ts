import { describe, expect, it } from 'vitest';
import { fileHunks } from './file-hunks.ts';
import type { LineEdit } from './line-edit.ts';

const built = ['import a from "a";', '', 'function run() {', '  a();', '  return 1;', '}', ''];

const edit = (firstLine: number, compiledLines: string[], text: string): LineEdit => ({
  sourceUrl: 'app.ts',
  scriptUrl: 'app.js',
  firstLine,
  compiledLines,
  savedLines: compiledLines,
  text,
  region: { startLine: 0, startColumn: 0, endLine: 0, endColumn: 0 },
});

describe('fileHunks', () => {
  it('finds nothing in an unchanged file', () => {
    expect(fileHunks(built, built, [])).toEqual([]);
  });

  it('keeps separate changes apart', () => {
    const typed = built.with(0, 'import b from "b";').with(4, '  return 2;');

    expect(fileHunks(built, typed, [])).toEqual([
      { range: { first: 0, last: 0 }, text: 'import b from "b";' },
      { range: { first: 4, last: 4 }, text: '  return 2;' },
    ]);
  });

  it('gives an added line the code line above it', () => {
    const typed = [...built.slice(0, 4), '  b();', ...built.slice(4)];

    expect(fileHunks(built, typed, [])).toEqual([{ range: { first: 3, last: 3 }, text: '  a();\n  b();' }]);
  });

  it('passes blank lines on the way to code', () => {
    const typed = [built[0] ?? '', '', 'const x = 1;', ...built.slice(1)];

    expect(fileHunks(built, typed, [])).toEqual([
      { range: { first: 0, last: 1 }, text: 'import a from "a";\n\nconst x = 1;\n' },
    ]);
  });

  it('removes lines', () => {
    const typed = built.toSpliced(3, 1);

    expect(fileHunks(built, typed, [])).toEqual([{ range: { first: 3, last: 3 }, text: '' }]);
  });

  it('grows over the earlier edits it touches', () => {
    const typed = built.with(4, '  return 3;');

    expect(fileHunks(built, typed, [edit(3, ['  a();', '  return 1;'], 'x')])).toEqual([
      { range: { first: 3, last: 4 }, text: '  a();\n  return 3;' },
    ]);
  });
});
