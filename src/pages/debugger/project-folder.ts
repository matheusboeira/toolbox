import { pathOf } from './scripts.ts';

/**
 * Where the files a page at `origin` serves live on disk; saving needs `isEditable`.
 */
export type ProjectFolder = { origin: string; folder: string; isEditable: boolean };

const WEBPACK_PREFIX = /^webpack:\/\/[^/]*\/(?:\.\/)?/;

export function isProjectFolder(value: unknown): value is ProjectFolder {
  return (
    typeof value === 'object' &&
    value !== null &&
    'origin' in value &&
    typeof value.origin === 'string' &&
    'folder' in value &&
    typeof value.folder === 'string' &&
    'isEditable' in value &&
    typeof value.isEditable === 'boolean'
  );
}

/**
 * The file's path relative to the project folder: Vite serves files by that path, webpack names them after it.
 */
export function projectPath(sourceUrl: string): string | undefined {
  const webpack = WEBPACK_PREFIX.exec(sourceUrl);
  const path = webpack === null ? pathOf(sourceUrl).replace(/^\//, '') : sourceUrl.slice(webpack[0].length);
  const withoutQuery = path.replace(/[?#].*$/, '');

  return withoutQuery === '' || withoutQuery.includes('://') ? undefined : withoutQuery;
}

export const folderName = (folder: string): string => folder.split(/[\\/]/).filter(Boolean).at(-1) ?? folder;
