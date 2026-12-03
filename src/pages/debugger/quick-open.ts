import { fuzzyMatch } from '@/lib/fuzzy.ts';
import { isLibrarySource, pathOf } from './scripts.ts';

export const MAX_QUICK_OPEN_FILES = 50;

/**
 * A match in the file name beats one that needs the folders; a dependency's file comes after the project's own.
 */
const NAME_BONUS = 1000;

const LIBRARY_PENALTY = 500;

export type QuickOpenFile = { url: string; name: string; folder: string; ranges: [number, number][] };

type Scored = QuickOpenFile & { score: number };

function splitPath(url: string): { name: string; folder: string } {
  const path = pathOf(url);
  const slash = path.lastIndexOf('/');

  return { name: path.slice(slash + 1), folder: path.slice(0, Math.max(slash, 0)) };
}

function scored(query: string, url: string): Scored | undefined {
  const { name, folder } = splitPath(url);
  const penalty = isLibrarySource(url) ? LIBRARY_PENALTY : 0;
  const byName = fuzzyMatch(query, name);
  if (byName !== undefined)
    return { url, name, folder, ranges: byName.ranges, score: byName.score + NAME_BONUS - penalty };

  const byPath = fuzzyMatch(query, `${folder}/${name}`);
  return byPath === undefined ? undefined : { url, name, folder, ranges: [], score: byPath.score - penalty };
}

/**
 * With nothing typed, the files visited last come first, then the project's own files by path.
 */
export function quickOpenFiles(query: string, urls: readonly string[], recent: readonly string[]): QuickOpenFile[] {
  const unique = [...new Set(urls)];

  if (query.trim() === '') {
    const rest = unique
      .filter((url) => !recent.includes(url) && !isLibrarySource(url))
      .sort((left, right) => pathOf(left).localeCompare(pathOf(right)));
    return [...recent, ...rest].slice(0, MAX_QUICK_OPEN_FILES).map((url) => ({ url, ...splitPath(url), ranges: [] }));
  }

  return unique
    .flatMap((url) => scored(query, url) ?? [])
    .sort((left, right) => right.score - left.score)
    .slice(0, MAX_QUICK_OPEN_FILES)
    .map(({ score: _score, ...file }) => file);
}
