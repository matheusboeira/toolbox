import { isLibrarySource, pathOf } from './scripts.ts';

export type FileRow =
  | { type: 'folder'; path: string; count: number; isOpen: boolean }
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

type FilePlace = ReturnType<typeof placeOf>;

export const folderOfFile = (url: string): string => placeOf(url).folder;

/**
 * Whether the file has a row of its own: library files and files read only from disk never do.
 */
export const isListedFile = (sources: ReadonlyMap<string, unknown>, url: string | undefined): url is string =>
  url !== undefined && sources.has(url) && !isLibrarySource(url);

export const isHiddenByFilter = (filter: string, url: string): boolean =>
  !pathOf(url).toLowerCase().includes(filter.trim().toLowerCase());

const fileRowOf = (place: FilePlace): FileRow => ({ type: 'file', url: place.url, name: place.name, path: place.path });

/**
 * While filtering, every folder opens, so the matches show whatever was collapsed.
 * shortcut: folders are a flat list, so collapsing `src/components` keeps `src/components/Form` open; upgrade to a
 * folder tree when nested folders get in the way.
 */
function folderRows(places: readonly FilePlace[], collapsedFolders: ReadonlySet<string>, isFiltering: boolean) {
  const folders = Map.groupBy(places, (place) => place.folder);

  return [...folders].flatMap(([path, files]): FileRow[] => {
    const isOpen = isFiltering || !collapsedFolders.has(path);

    return [{ type: 'folder', path, count: files.length, isOpen }, ...(isOpen ? files.map(fileRowOf) : [])];
  });
}

export type FileRowOptions = { filter: string; isInternalShown: boolean; collapsedFolders: ReadonlySet<string> };

/**
 * Project files grouped under their folder, then the dev server's own files folded into one row.
 */
export function fileRows(
  urls: Iterable<string>,
  { filter, isInternalShown, collapsedFolders }: FileRowOptions,
): FileRow[] {
  const places = [...urls]
    .filter((url) => !isLibrarySource(url) && !isHiddenByFilter(filter, url))
    .map(placeOf)
    .sort((left, right) => left.folder.localeCompare(right.folder) || left.name.localeCompare(right.name));
  const internal = places.filter((place) => isInternalSource(place.url));
  const project = folderRows(
    places.filter((place) => !isInternalSource(place.url)),
    collapsedFolders,
    filter.trim() !== '',
  );

  if (internal.length === 0) return project;

  return [
    ...project,
    { type: 'internal', count: internal.length },
    ...(isInternalShown ? internal.map(fileRowOf) : []),
  ];
}
