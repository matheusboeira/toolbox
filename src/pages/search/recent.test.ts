import { describe, expect, it } from 'vitest';
import { isRecentSearch, MAX_RECENT, matchingSearches, rememberSearch } from './recent.ts';

describe('rememberSearch', () => {
  it('puts the newest search first', () => {
    const list = rememberSearch([{ text: 'alpha', mode: 'content' }], { text: 'beta', mode: 'content' });

    expect(list.map((search) => search.text)).toEqual(['beta', 'alpha']);
  });

  it('replaces a search the new one goes on from, ignoring case', () => {
    const list = rememberSearch([{ text: 'Use', mode: 'content' }], { text: 'useEngine', mode: 'content' });

    expect(list).toEqual([{ text: 'useEngine', mode: 'content' }]);
  });

  it('keeps the same text searched in another mode, and a shorter search after a longer one', () => {
    const kept = [{ text: 'use', mode: 'all' as const }];

    expect(rememberSearch(kept, { text: 'useEngine', mode: 'content' })).toHaveLength(2);
    expect(rememberSearch([{ text: 'useEngine', mode: 'content' }], { text: 'use', mode: 'content' })).toHaveLength(2);
  });

  it(`keeps at most ${MAX_RECENT}`, () => {
    const many = Array.from({ length: MAX_RECENT }, (_, index) => ({ text: `term${index}`, mode: 'all' as const }));

    expect(rememberSearch(many, { text: 'new', mode: 'all' })).toHaveLength(MAX_RECENT);
  });
});

describe('matchingSearches', () => {
  const list = [
    { text: 'useEngine', mode: 'content' as const },
    { text: 'Code.exe', mode: 'apps' as const },
  ];

  it('lists every search while nothing is typed', () => {
    expect(matchingSearches(list, '  ')).toEqual(list);
  });

  it('keeps the searches holding the typed text, ignoring case, but not the one typed already', () => {
    expect(matchingSearches(list, 'ENG')).toEqual([list[0]]);
    expect(matchingSearches(list, 'useengine')).toEqual([]);
  });
});

describe('isRecentSearch', () => {
  it('accepts what was saved and refuses anything else', () => {
    expect(isRecentSearch({ text: 'x', mode: 'apps' })).toBe(true);
    expect(isRecentSearch({ text: 'x', mode: 'everything' })).toBe(false);
  });
});
