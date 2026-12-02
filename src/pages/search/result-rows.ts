import type { FoundFile } from '@/api/search.ts';

export type ResultRow = { fileIndex: number; hitIndex: number | undefined };

export function resultRows(files: readonly FoundFile[]): ResultRow[] {
  return files.flatMap((file, fileIndex) => [
    { fileIndex, hitIndex: undefined },
    ...file.hits.map((_, hitIndex) => ({ fileIndex, hitIndex })),
  ]);
}
