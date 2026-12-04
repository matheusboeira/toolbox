import { describe, expect, it } from 'vitest';
import {
  editedRows,
  generatedRegions,
  isLineChanged,
  isVerbatim,
  type LineEdit,
  rangeText,
  regionText,
  unsavedChanges,
  withEditedLines,
} from './line-edit.ts';
import type { Mapping } from './source-map.ts';

const at = (generatedLine: number, generatedColumn: number, originalLine: number, originalColumn = 0): Mapping => ({
  generatedLine,
  generatedColumn,
  sourceIndex: 0,
  originalLine,
  originalColumn,
});

const generated = ['function save(user) {', '  if (user.isAdmin) { audit(); }', '}'].join('\n');

const edit = (firstLine: number, compiledLines: string[], text: string, savedLines = compiledLines): LineEdit => ({
  sourceUrl: 'app.ts',
  scriptUrl: 'app.js',
  firstLine,
  compiledLines,
  savedLines,
  text,
  region: { startLine: 0, startColumn: 0, endLine: 0, endColumn: 0 },
});

describe('generatedRegions', () => {
  const lines = generated.split('\n');

  it('spans from the first mapping to the next code, or the line end', () => {
    const mappings = [at(0, 0, 4), at(1, 2, 5), at(1, 6, 5), at(1, 22, 6), at(2, 0, 7)];

    expect(generatedRegions(mappings, 0, [{ first: 5, last: 5 }], lines)[0]).toEqual({
      startLine: 1,
      startColumn: 2,
      endLine: 1,
      endColumn: 22,
    });
    expect(generatedRegions(mappings, 0, [{ first: 5, last: 6 }], lines)[0]).toEqual({
      startLine: 1,
      startColumn: 2,
      endLine: 1,
      endColumn: lines[1]?.length,
    });
  });

  it('ignores the mapping Vite adds at the start of the next generated line', () => {
    const mappings = [at(1, 2, 5), at(1, 6, 5, 4), at(2, 0, 5, 4), at(2, 0, 6)];

    expect(generatedRegions(mappings, 0, [{ first: 5, last: 5 }], lines)[0]).toEqual({
      startLine: 1,
      startColumn: 2,
      endLine: 1,
      endColumn: lines[1]?.length,
    });
  });

  it('covers several generated lines for a block', () => {
    const mappings = [at(0, 0, 3), at(1, 2, 4), at(2, 0, 5)];

    expect(regionText(lines, generatedRegions(mappings, 0, [{ first: 3, last: 5 }], lines)[0] ?? never())).toBe(
      generated,
    );
  });

  it('finds every range in one pass', () => {
    const mappings = [at(0, 0, 4), at(1, 2, 5), at(1, 22, 6), at(2, 0, 7)];

    expect(
      generatedRegions(
        mappings,
        0,
        [
          { first: 4, last: 4 },
          { first: 7, last: 7 },
          { first: 9, last: 9 },
        ],
        lines,
      ),
    ).toEqual([
      { startLine: 0, startColumn: 0, endLine: 0, endColumn: lines[0]?.length },
      { startLine: 2, startColumn: 0, endLine: 2, endColumn: lines[2]?.length },
      undefined,
    ]);
  });

  it('refuses code mixed with other lines', () => {
    expect(
      generatedRegions([at(1, 2, 5), at(1, 6, 6), at(1, 9, 5)], 0, [{ first: 5, last: 5 }], lines)[0],
    ).toBeUndefined();
    expect(generatedRegions([at(1, 2, 5)], 0, [{ first: 9, last: 9 }], lines)[0]).toBeUndefined();
  });
});

describe('isVerbatim', () => {
  it('ignores spacing, semicolons, quotes, trailing commas and comment lines', () => {
    expect(isVerbatim('    if (user.isAdmin) {', 'if (user.isAdmin)  {')).toBe(true);
    expect(isVerbatim('  this.save()', 'this.save();')).toBe(true);
    expect(isVerbatim("run('a',)\n\n// why\nstop()", 'run("a");\nstop();')).toBe(true);
  });

  it('refuses code the compiler changed', () => {
    expect(isVerbatim('const total = sum(items);', 'var total = sum(items);')).toBe(false);
    expect(isVerbatim('get(url)', '_http__WEBPACK_IMPORTED_MODULE_0__.get(url)')).toBe(false);
  });
});

describe('editedRows', () => {
  it('keeps the line count: removed lines are null, added ones join the last line', () => {
    expect(editedRows(edit(4, ['a', 'b', 'c'], 'x'))).toEqual(['x', null, null]);
    expect(editedRows(edit(4, ['a', 'b'], 'x\ny\nz'))).toEqual(['x', 'y\nz']);
  });
});

describe('ranges', () => {
  const edits = [edit(4, ['a', 'b'], 'x\ny\nz'), edit(9, ['c'], 'w')];

  it('shows each edit as typed', () => {
    const lines = ['0', '1', '2', '3', 'x', 'y\nz', '6'];

    expect(rangeText(lines, edits, 'app.ts', { first: 3, last: 6 })).toBe('3\nx\ny\nz\n6');
  });

  it('marks only the lines that differ from the disk', () => {
    expect(isLineChanged(edits, 'app.ts', 4)).toBe(true);
    expect(isLineChanged([edit(4, ['a', 'b'], 'a\nc')], 'app.ts', 4)).toBe(false);
  });
});

describe('saving and reloading', () => {
  const source = { url: 'app.ts', scriptId: '1', sourceIndex: 0, lines: ['a', 'b', 'c', 'd'] };

  it('lists changed lines, null for a removed one', () => {
    expect(unsavedChanges([edit(1, ['b', 'c'], 'B')], source)).toEqual([
      { line: 1, expected: 'b', text: 'B' },
      { line: 2, expected: 'c', text: null },
    ]);
  });

  it('writes the edits over reloaded sources', () => {
    const sources = new Map([[source.url, source]]);

    expect(withEditedLines(sources, [edit(1, ['b', 'c'], 'B')]).get('app.ts')?.lines).toEqual(['a', 'B', '', 'd']);
  });
});

function never(): never {
  throw new Error('expected a region');
}
