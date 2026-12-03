import { describe, expect, it } from 'vitest';
import { fuzzyMatch } from './fuzzy.ts';

const score = (query: string, text: string) => fuzzyMatch(query, text)?.score ?? Number.NEGATIVE_INFINITY;

describe('fuzzyMatch', () => {
  it('needs every typed character, in order, ignoring case and spaces', () => {
    expect(fuzzyMatch('sgn frm', 'sign-in.form.tsx')?.ranges).toEqual([
      [0, 1],
      [2, 4],
      [8, 9],
      [10, 12],
    ]);
    expect(fuzzyMatch('xyz', 'sign-in.form.tsx')).toBeUndefined();
    expect(fuzzyMatch('', 'anything')).toEqual({ score: 0, ranges: [] });
  });

  it('ranks a run of characters over scattered ones, and word starts over the middle of words', () => {
    expect(score('form', 'sign-in.form.tsx')).toBeGreaterThan(score('form', 'f-o-r-m.ts'));
    expect(score('uau', 'useAuth.ts')).toBeGreaterThan(score('uau', 'queue.ts'));
    expect(score('auth', 'auth.ts')).toBeGreaterThan(score('auth', 'oauth.ts'));
  });
});
