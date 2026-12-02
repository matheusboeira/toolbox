import { describe, expect, it } from 'vitest';
import { findInLines, rangesByLine } from './find-in-lines.ts';

describe('findInLines', () => {
  const lines = ['const engine = useEngine();', '', 'return ENGINE.state;'];

  it('finds every occurrence, ignoring case, in reading order', () => {
    expect(findInLines(lines, 'engine')).toEqual([
      { line: 0, start: 6, end: 12 },
      { line: 0, start: 18, end: 24 },
      { line: 2, start: 7, end: 13 },
    ]);
  });

  it('finds nothing for an empty query', () => {
    expect(findInLines(lines, '')).toEqual([]);
  });

  it('does not overlap matches', () => {
    expect(findInLines(['aaaa'], 'aa')).toHaveLength(2);
  });
});

describe('rangesByLine', () => {
  it('groups the ranges by line', () => {
    expect(
      rangesByLine([
        { line: 0, start: 1, end: 2 },
        { line: 0, start: 4, end: 5 },
        { line: 3, start: 0, end: 1 },
      ]),
    ).toEqual(
      new Map([
        [
          0,
          [
            [1, 2],
            [4, 5],
          ],
        ],
        [3, [[0, 1]]],
      ]),
    );
  });
});
