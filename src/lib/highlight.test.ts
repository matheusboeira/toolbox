import { describe, expect, it } from 'vitest';
import { splitByRanges, splitTokensByRanges } from './highlight.ts';

describe('splitTokensByRanges', () => {
  const keyword = { color: 'red' };
  const name = { color: 'blue' };

  it('cuts colored tokens where a match starts and ends, keeping each token color', () => {
    expect(
      splitTokensByRanges(
        [
          { content: 'const ', style: keyword },
          { content: 'useEngine', style: name },
        ],
        [[3, 9]],
      ),
    ).toEqual([
      { text: 'con', start: 0, isMatch: false, style: keyword },
      { text: 'st ', start: 3, isMatch: true, style: keyword },
      { text: 'use', start: 6, isMatch: true, style: name },
      { text: 'Engine', start: 9, isMatch: false, style: name },
    ]);
  });

  it('keeps an uncolored line whole', () => {
    expect(splitTokensByRanges([{ content: 'abc', style: undefined }], [])).toEqual([
      { text: 'abc', start: 0, isMatch: false, style: undefined },
    ]);
  });
});

describe('splitByRanges', () => {
  it('marks the matched pieces', () => {
    expect(splitByRanges('const engine = useEngine();', [[15, 24]])).toEqual([
      { text: 'const engine = ', start: 0, isMatch: false },
      { text: 'useEngine', start: 15, isMatch: true },
      { text: '();', start: 24, isMatch: false },
    ]);
  });

  it('keeps the whole line plain without ranges', () => {
    expect(splitByRanges('abc', [])).toEqual([{ text: 'abc', start: 0, isMatch: false }]);
  });

  it('clips a range that reaches past a cut line and skips overlaps', () => {
    expect(
      splitByRanges('abcdef', [
        [4, 10],
        [5, 6],
      ]),
    ).toEqual([
      { text: 'abcd', start: 0, isMatch: false },
      { text: 'ef', start: 4, isMatch: true },
    ]);
  });
});
