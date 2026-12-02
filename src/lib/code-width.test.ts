import { describe, expect, it } from 'vitest';
import { TAB_SIZE, widestLine } from './code-width.ts';

describe('widestLine', () => {
  it('is the longest line in characters, a tab counting as its full width', () => {
    expect(widestLine(['ab', 'abcd', ''])).toBe(4);
    expect(widestLine(['\t\tx'])).toBe(2 * TAB_SIZE + 1);
  });

  it('is 0 for no lines', () => {
    expect(widestLine([])).toBe(0);
  });
});
