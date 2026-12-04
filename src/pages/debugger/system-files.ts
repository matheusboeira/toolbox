import type { FoundFile } from '@/api/search.ts';
import { diskPathOf, hitOnDisk, relativeTo, slashed } from './disk-hits.ts';
import { pathOf } from './scripts.ts';
import type { SourceHits } from './search-sources.ts';

/**
 * A file of the system folders opens in a tab like the page's files, under a `file:` address the page never loads.
 */
const SYSTEM_PREFIX = 'file:///';

export const systemUrl = (path: string): string =>
  `${SYSTEM_PREFIX}${path.replaceAll('\\', '/').split('/').map(encodeURIComponent).join('/')}`;

export const systemPathOf = (url: string): string | undefined =>
  url.startsWith(SYSTEM_PREFIX) ? pathOf(url).replace(/^\/+/, '').replaceAll('/', '\\') : undefined;

/**
 * Where on disk the tab's file lives: the system file itself, or the page's file in the project folder.
 */
export const filePathOf = (projectFolder: string | undefined, url: string): string | undefined =>
  systemPathOf(url) ?? (projectFolder === undefined ? undefined : diskPathOf(projectFolder, url));

const isInside = (folder: string, path: string): boolean =>
  relativeTo(folder, path) !== undefined || slashed(folder).toLowerCase() === slashed(path).toLowerCase();

/**
 * A project folder inside a system folder is walked with it, so it is not walked twice.
 */
export function searchRoots(projectFolder: string | undefined, systemFolders: readonly string[]): string[] {
  if (projectFolder === undefined || systemFolders.some((folder) => isInside(folder, projectFolder))) {
    return [...systemFolders];
  }

  return [projectFolder, ...systemFolders];
}

/**
 * The project folder's files belong to the page, so only the others are the system's.
 */
export function systemHits(
  found: readonly FoundFile[],
  projectFolder: string | undefined,
  isInScope: (url: string) => boolean,
): SourceHits[] {
  return found.flatMap((file) => {
    const url = systemUrl(file.path);
    const isProjectFile = projectFolder !== undefined && relativeTo(projectFolder, file.path) !== undefined;

    return isProjectFile || !isInScope(url) ? [] : [{ url, diskPath: undefined, hits: file.hits.map(hitOnDisk) }];
  });
}
