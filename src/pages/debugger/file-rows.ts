import { isLibrarySource, pathOf } from './scripts.ts';

export type FileRow =
  | { type: 'folder'; path: string }
  | { type: 'file'; url: string; name: string; path: string }
  | { type: 'internal'; count: number };

/**
 * What the dev server serves for itself (`/@vite/client`, `/@id/…`, `__vite-optional-peer-dep:…`), not the project.
 */
export function isInternalSource(url: string): boolean {
  const path = pathOf(url);

  return path.startsWith('/@') || url.includes('__vite') || !path.startsWith('/');
}

const placeOf = (url: string) => {
  const path = pathOf(url);
  const cut = path.lastIndexOf('/');

  return { url, path, folder: path.slice(0, Math.max(cut, 0)).replace(/^\//, ''), name: path.slice(cut + 1) };
};

/**
 * Project files grouped under their folder, then the dev server's own files folded into one row.
 */
export function fileRows(urls: Iterable<string>, filter: string, isInternalShown: boolean): FileRow[] {
  const wanted = filter.trim().toLowerCase();
  const places = [...urls]
    .filter((url) => !isLibrarySource(url) && pathOf(url).toLowerCase().includes(wanted))
    .map(placeOf)
    .sort((left, right) => left.folder.localeCompare(right.folder) || left.name.localeCompare(right.name));
  const internal = places.filter((place) => isInternalSource(place.url));
  let folder: string | undefined;

  const project = places
    .filter((place) => !isInternalSource(place.url))
    .flatMap((place): FileRow[] => {
      const header: FileRow[] = place.folder === folder ? [] : [{ type: 'folder', path: place.folder }];

      folder = place.folder;
      return [...header, { type: 'file', url: place.url, name: place.name, path: place.path }];
    });

  if (internal.length === 0) return project;

  const internalFiles = internal.map(
    (place): FileRow => ({ type: 'file', url: place.url, name: place.name, path: place.path }),
  );
  return [...project, { type: 'internal', count: internal.length }, ...(isInternalShown ? internalFiles : [])];
}
