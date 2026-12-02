import { SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { pushRecent } from '@/lib/recent-list.ts';

export const MAX_RECENT = 10;

export type RecentSearch = { text: string; mode: SearchMode };

export function isRecentSearch(value: unknown): value is RecentSearch {
  return (
    typeof value === 'object' &&
    value !== null &&
    'text' in value &&
    typeof value.text === 'string' &&
    'mode' in value &&
    SEARCH_MODES.some((mode) => mode === value.mode)
  );
}

export function rememberSearch(list: readonly RecentSearch[], search: RecentSearch): RecentSearch[] {
  const text = search.text.toLowerCase();

  return pushRecent(
    list,
    search,
    (kept) => kept.mode === search.mode && text.startsWith(kept.text.toLowerCase()),
    MAX_RECENT,
  );
}

export function matchingSearches(list: readonly RecentSearch[], typed: string): RecentSearch[] {
  const wanted = typed.trim().toLowerCase();

  return list.filter((recent) => {
    const text = recent.text.toLowerCase();

    return text.includes(wanted) && text !== wanted;
  });
}
