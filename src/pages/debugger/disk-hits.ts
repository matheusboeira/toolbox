import type { FoundFile, LineHit } from '@/api/search.ts';
import { projectPath } from './project-folder.ts';
import type { Source } from './scripts.ts';
import type { SourceHit, SourceHits, SourceSearch } from './search-sources.ts';

/**
 * Where a page's files live on disk, and the address the page serves them from.
 */
export type ProjectPlace = { origin: string; folder: string };

export const slashed = (path: string): string => path.replaceAll('\\', '/').replace(/\/+$/, '');

/**
 * Windows paths compare without case, as the file system does.
 */
export function relativeTo(folder: string, path: string): string | undefined {
  const root = `${slashed(folder)}/`;
  const file = slashed(path);

  return file.toLowerCase().startsWith(root.toLowerCase()) ? file.slice(root.length) : undefined;
}

/**
 * shortcut: the address assumes the dev server serves a file by its path in the project, as Vite does; webpack's
 * `webpack://` names would need their own mapping.
 */
export const diskUrl = (place: ProjectPlace, relative: string): string =>
  `${place.origin}/${relative.split('/').map(encodeURIComponent).join('/')}`;

/**
 * Where the file a page address names lives in the project folder, the reverse of `diskUrl`.
 */
export function diskPathOf(folder: string, url: string): string | undefined {
  const relative = projectPath(url);

  return relative === undefined ? undefined : `${slashed(folder)}/${relative}`;
}

export function hitOnDisk({ line, text, ranges }: LineHit): SourceHit {
  const trimmed = text.trimStart();
  const indent = text.length - trimmed.length;

  return { line: line - 1, text: trimmed, ranges: ranges.map(([start, end]) => [start - indent, end - indent]) };
}

const hitsOnDisk = (file: FoundFile, url: string): SourceHits => ({
  url,
  diskPath: file.path,
  hits: file.hits.map(hitOnDisk),
});

/**
 * Files the page has loaded are already searched in the browser, so only the others are added.
 */
export function withDiskHits(
  search: SourceSearch,
  found: readonly FoundFile[],
  place: ProjectPlace,
  context: { sources: Iterable<Source>; isInScope: (url: string) => boolean },
): SourceSearch {
  const loaded = new Set([...context.sources].map((source) => projectPath(source.url)));
  const added = found.flatMap((file) => {
    const relative = relativeTo(place.folder, file.path);
    const url = relative === undefined ? undefined : diskUrl(place, relative);

    return url === undefined || loaded.has(relative) || !context.isInScope(url) ? [] : [hitsOnDisk(file, url)];
  });
  const addedCount = added.reduce((sum, file) => sum + file.hits.length, 0);

  return { ...search, files: [...search.files, ...added], hitCount: search.hitCount + addedCount };
}
