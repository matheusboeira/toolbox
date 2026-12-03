import { describe, expect, it } from 'vitest';
import { withWatch } from './watch-expressions.ts';

describe('withWatch', () => {
  it('adds the trimmed expression at the end', () => {
    expect(withWatch(['user'], '  user.name ')).toEqual(['user', 'user.name']);
  });

  it('ignores blank text and expressions already watched', () => {
    expect(withWatch(['user'], '   ')).toEqual(['user']);
    expect(withWatch(['user'], 'user ')).toEqual(['user']);
  });
});
