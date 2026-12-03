import type { FoundFile } from '@/api/search.ts';

export type FavoriteFile = { path: string; name: string };

export function isFavoriteFile(value: unknown): value is FavoriteFile {
  return (
    typeof value === 'object' &&
    value !== null &&
    'path' in value &&
    typeof value.path === 'string' &&
    'name' in value &&
    typeof value.name === 'string'
  );
}

export function toggleFavorite(list: readonly FavoriteFile[], file: FavoriteFile): FavoriteFile[] {
  const isFavorite = list.some((kept) => kept.path === file.path);

  return isFavorite ? list.filter((kept) => kept.path !== file.path) : [...list, { path: file.path, name: file.name }];
}

export function matchingFavorites(list: readonly FavoriteFile[], typed: string): FavoriteFile[] {
  const wanted = typed.trim().toLowerCase();

  return list.filter((favorite) => favorite.name.toLowerCase().includes(wanted));
}

/**
 * A favorite is stored without its size, so the preview shows none.
 */
export const UNKNOWN_SIZE = -1;

export const favoriteAsFound = ({ path, name }: FavoriteFile): FoundFile => ({
  path,
  name,
  size: UNKNOWN_SIZE,
  modifiedMs: 0,
  hits: [],
});
