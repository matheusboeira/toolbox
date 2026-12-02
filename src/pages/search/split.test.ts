import { describe, expect, it } from 'vitest';
import { DEFAULT_SPLIT, MAX_SPLIT, MIN_SPLIT, splitAt, storedSplit } from './split.ts';

describe('splitAt', () => {
  it('is where the pointer sits across the container', () => {
    expect(splitAt(600, 100, 1000)).toBe(0.5);
  });

  it('keeps both panels usable', () => {
    expect(splitAt(110, 100, 1000)).toBe(MIN_SPLIT);
    expect(splitAt(1090, 100, 1000)).toBe(MAX_SPLIT);
  });
});

describe('storedSplit', () => {
  it('reads a saved ratio and falls back for anything else', () => {
    expect(storedSplit('0.6')).toBe(0.6);
    expect(storedSplit('0.99')).toBe(MAX_SPLIT);
    expect(storedSplit('wide')).toBe(DEFAULT_SPLIT);
    expect(storedSplit(undefined)).toBe(DEFAULT_SPLIT);
  });
});
