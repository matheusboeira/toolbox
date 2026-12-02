import { SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { pushRecent } from '@/lib/recent-list.ts';

export const MAX_RECENT = 10;

export type RecentSearch = { text: string; mode: SearchMode; isPinned?: boolean };

export function isRecentSearch(value: unknown): value is RecentSearch {
  return (
    typeof value === 'object' &&
    value !== null &&
    'text' in value &&
    typeof value.text === 'string' &&
    'mode' in value &&
    SEARCH_MODES.some((mode) => mode === value.mode) &&
    (!('isPinned' in value) || typeof value.isPinned === 'boolean')
  );
}

const isSame = (left: RecentSearch, right: RecentSearch): boolean =>
  left.mode === right.mode && left.text.toLowerCase() === right.text.toLowerCase();

const pinnedFirst = (list: readonly RecentSearch[]): RecentSearch[] => [
  ...list.filter((search) => search.isPinned),
  ...list.filter((search) => !search.isPinned),
];

export function rememberSearch(list: readonly RecentSearch[], search: RecentSearch): RecentSearch[] {
  const pinned = list.filter((kept) => kept.isPinned);
  if (pinned.some((kept) => isSame(kept, search))) return [...list];

  const text = search.text.toLowerCase();
  const recent = pushRecent(
    list.filter((kept) => !kept.isPinned),
    search,
    (kept) => kept.mode === search.mode && text.startsWith(kept.text.toLowerCase()),
    MAX_RECENT,
  );

  return [...pinned, ...recent];
}

export function togglePin(list: readonly RecentSearch[], search: RecentSearch): RecentSearch[] {
  return pinnedFirst(
    list.map((kept) => {
      if (!isSame(kept, search)) return kept;

      return kept.isPinned
        ? { text: kept.text, mode: kept.mode }
        : { text: kept.text, mode: kept.mode, isPinned: true };
    }),
  );
}

export function clearUnpinned(list: readonly RecentSearch[]): RecentSearch[] {
  return list.filter((search) => search.isPinned);
}

export function matchingSearches(list: readonly RecentSearch[], typed: string): RecentSearch[] {
  const wanted = typed.trim().toLowerCase();

  return list.filter((recent) => {
    const text = recent.text.toLowerCase();

    return text.includes(wanted) && text !== wanted;
  });
}

export function ghostSuggestion(list: readonly RecentSearch[], typed: string): RecentSearch | undefined {
  const wanted = typed.toLowerCase();
  if (wanted.trim() === '') return undefined;

  return list.find((recent) => recent.text.length > typed.length && recent.text.toLowerCase().startsWith(wanted));
}
