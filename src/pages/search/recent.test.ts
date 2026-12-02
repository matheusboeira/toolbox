import { describe, expect, it } from 'vitest';
import {
  clearUnpinned,
  ghostSuggestion,
  isRecentSearch,
  MAX_RECENT,
  matchingSearches,
  rememberSearch,
  togglePin,
} from './recent.ts';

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

describe('pinned searches', () => {
  const pinned = { text: 'useEngine', mode: 'content' as const, isPinned: true };

  it('stay on top and never leave for newer searches', () => {
    const many = Array.from({ length: MAX_RECENT }, (_, index) => ({ text: `term${index}`, mode: 'all' as const }));
    const list = rememberSearch([pinned, ...many], { text: 'new', mode: 'all' });

    expect(list[0]).toEqual(pinned);
    expect(list).toHaveLength(MAX_RECENT + 1);
  });

  it('are neither replaced by a longer search nor repeated by the same one', () => {
    expect(rememberSearch([pinned], { text: 'useEngineX', mode: 'content' })).toEqual([
      pinned,
      { text: 'useEngineX', mode: 'content' },
    ]);
    expect(rememberSearch([pinned], { text: 'USEENGINE', mode: 'content' })).toEqual([pinned]);
  });

  it('pin and unpin, moving to the pinned group', () => {
    const list = [
      { text: 'a', mode: 'all' as const },
      { text: 'b', mode: 'all' as const },
    ];
    const pinnedB = togglePin(list, { text: 'b', mode: 'all' });

    expect(pinnedB.map((search) => [search.text, search.isPinned])).toEqual([
      ['b', true],
      ['a', undefined],
    ]);
    expect(togglePin(pinnedB, { text: 'b', mode: 'all' })).toEqual([
      { text: 'b', mode: 'all' },
      { text: 'a', mode: 'all' },
    ]);
  });

  it('survive clearing the history', () => {
    expect(clearUnpinned([pinned, { text: 'x', mode: 'all' }])).toEqual([pinned]);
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

describe('ghostSuggestion', () => {
  const list = [
    { text: 'useSearch', mode: 'content' as const, isPinned: true },
    { text: 'useEngine', mode: 'content' as const },
    { text: 'Code.exe', mode: 'apps' as const },
  ];

  it('completes from the first search that starts with what is typed, pinned ones first', () => {
    expect(ghostSuggestion(list, 'use')).toEqual(list[0]);
    expect(ghostSuggestion(list, 'useE')).toEqual(list[1]);
    expect(ghostSuggestion(list, 'co')).toEqual(list[2]);
  });

  it('offers nothing for an empty box, a finished word or a search that only contains the text', () => {
    expect(ghostSuggestion(list, '')).toBeUndefined();
    expect(ghostSuggestion(list, 'useEngine')).toBeUndefined();
    expect(ghostSuggestion(list, 'Engine')).toBeUndefined();
  });
});
