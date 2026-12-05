import { describe, expect, it } from 'vitest';
import { type DiffRow, diffBlocks, diffSummary, splitLines, splitRows, unifiedRows } from './text-diff.ts';

const STRICT = { isIgnoringSpaces: false, isIgnoringCase: false };

const lines = (count: number, prefix = 'line'): string =>
  Array.from({ length: count }, (_, index) => `${prefix} ${index + 1}`).join('\n');

const rowText = (row: DiffRow): string => {
  if (row.kind === 'fold') return `… ${row.count}`;
  if (row.kind === 'same') return `  ${row.text}`;
  const side = row.left ?? row.right;
  const sign = row.left === undefined ? '+' : '-';
  return `${row.left && row.right ? '~' : sign} ${side?.pieces.map((piece) => piece.text).join('') ?? ''}`;
};

describe('splitLines', () => {
  it('splits on either line ending and drops the empty line after a final newline', () => {
    expect(splitLines('a\r\nb\n')).toEqual(['a', 'b']);
    expect(splitLines('')).toEqual([]);
  });
});

describe('diffBlocks', () => {
  it('pairs a changed line with its new version and marks only the changed words', () => {
    const [, change] = diffBlocks('a\n"version": "0.1.0"\nc', 'a\n"version": "0.2.0"\nc', STRICT);

    expect(change).toMatchObject({ kind: 'change' });
    if (change?.kind !== 'change') return;
    expect(change.removed[0]?.number).toBe(2);
    expect(change.added[0]?.pieces.filter((piece) => piece.isChanged).map((piece) => piece.text)).toEqual(['2']);
  });

  it('does not tell a last line apart from the same line followed by more', () => {
    expect(diffSummary(diffBlocks('a\nb', 'a\nb\nc', STRICT))).toEqual({ added: 1, removed: 0, changes: 1 });
  });

  it('can ignore spaces and letter case', () => {
    expect(diffSummary(diffBlocks('  Value', 'value  ', STRICT)).changes).toBe(1);
    expect(
      diffSummary(diffBlocks('  Value', 'value  ', { isIgnoringSpaces: true, isIgnoringCase: true })).changes,
    ).toBe(0);
  });
});

describe('splitRows', () => {
  it('shows a few equal lines around each change and folds the rest', () => {
    const left = lines(20);
    const right = left.replace('line 10', 'line ten');
    const { rows, changeStarts } = splitRows(diffBlocks(left, right, STRICT));

    expect(rows.map(rowText)).toEqual([
      '… 6',
      '  line 7',
      '  line 8',
      '  line 9',
      '~ line 10',
      '  line 11',
      '  line 12',
      '  line 13',
      '… 7',
    ]);
    expect(changeStarts).toEqual([4]);
  });

  it('keeps a single equal line in sight instead of folding it', () => {
    const { rows } = splitRows(diffBlocks(lines(4), lines(4).replace('line 4', 'line four'), STRICT));

    expect(rows.map(rowText)).toEqual(['  line 1', '  line 2', '  line 3', '~ line 4']);
  });
});

describe('unifiedRows', () => {
  it('lists the removed lines of a change before the added ones', () => {
    const { rows } = unifiedRows(diffBlocks('a\nb\nc', 'a\nB\nC\nc', STRICT));

    expect(rows.map(rowText)).toEqual(['  a', '- b', '+ B', '+ C', '  c']);
  });
});
