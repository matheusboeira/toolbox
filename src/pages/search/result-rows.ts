import type { FoundFile } from '@/api/search.ts';
import { folderOf } from '@/lib/format.ts';

export type ResultRow = { fileIndex: number; hitIndex: number | undefined };

export function resultRows(files: readonly FoundFile[]): ResultRow[] {
  return files.flatMap((file, fileIndex) => [
    { fileIndex, hitIndex: undefined },
    ...file.hits.map((_, hitIndex) => ({ fileIndex, hitIndex })),
  ]);
}

/**
 * `folder` is relative to the search folder holding the file, the deepest when they nest; `rootName` names that
 * folder, or is undefined when none holds it.
 */
export type FilePlace = { rootName: string | undefined; folder: string };

const withoutTrailingSlash = (path: string): string => path.replace(/\\+$/, '');

const isInside = (folder: string, root: string): boolean => {
  const lowerFolder = folder.toLowerCase();
  const lowerRoot = withoutTrailingSlash(root).toLowerCase();

  return lowerFolder === lowerRoot || lowerFolder.startsWith(`${lowerRoot}\\`);
};

/**
 * The deepest of `roots` holding the file, as `roots` spells it.
 */
function rootOf(path: string, roots: readonly string[]): string | undefined {
  const folder = folderOf(path);

  return roots
    .filter((candidate) => isInside(folder, withoutTrailingSlash(candidate)))
    .sort((left, right) => withoutTrailingSlash(right).length - withoutTrailingSlash(left).length)[0];
}

export function placeOf(path: string, roots: readonly string[]): FilePlace {
  const folder = folderOf(path);
  const found = rootOf(path, roots);
  if (found === undefined) return { rootName: undefined, folder };

  const root = withoutTrailingSlash(found);
  return { rootName: root.split('\\').at(-1), folder: folder.slice(root.length + 1) };
}

/**
 * How many of the files each search folder holds, keyed by the folder as `roots` spells it.
 */
export function filesPerRoot(files: readonly FoundFile[], roots: readonly string[]): ReadonlyMap<string, number> {
  const counts = new Map<string, number>();

  for (const file of files) {
    const root = rootOf(file.path, roots);
    if (root !== undefined) counts.set(root, (counts.get(root) ?? 0) + 1);
  }
  return counts;
}
