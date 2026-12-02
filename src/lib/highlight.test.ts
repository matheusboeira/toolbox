import { describe, expect, it } from 'vitest';
import { splitByRanges } from './highlight.ts';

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
