import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { isLibrarySource, type Source } from './scripts.ts';

export const MAX_SOURCE_HITS = 150;

/**
 * `line` counts from 0; `text` is the line without its indentation, and `ranges` are offsets in that text.
 */
export type SourceHit = { line: number; text: string; ranges: [number, number][] };

export type SourceHits = { url: string; hits: SourceHit[] };

export type SourceSearch = { files: SourceHits[]; hitCount: number; isTruncated: boolean };

export type HitRow = { type: 'file'; url: string; count: number } | { type: 'hit'; url: string; hit: SourceHit };

function unindented(text: string, ranges: readonly [number, number][]): Pick<SourceHit, 'text' | 'ranges'> {
  const trimmed = text.trimStart();
  const indent = text.length - trimmed.length;

  return { text: trimmed, ranges: ranges.map(([start, end]) => [start - indent, end - indent]) };
}

function hitsIn(source: Source, query: string): SourceHit[] {
  const byLine = rangesByLine(findInLines(source.lines, query));

  return [...byLine].map(([line, ranges]) => ({ line, ...unindented(source.lines[line] ?? '', ranges) }));
}

export function searchSources(sources: Iterable<Source>, query: string): SourceSearch {
  const wanted = query.trim();
  const files: SourceHits[] = [];
  let hitCount = 0;

  if (wanted === '') return { files, hitCount, isTruncated: false };

  const searched = [...sources]
    .filter((source) => !isLibrarySource(source.url))
    .sort((left, right) => left.url.localeCompare(right.url));

  for (const source of searched) {
    const hits = hitsIn(source, wanted).slice(0, MAX_SOURCE_HITS - hitCount);

    if (hits.length > 0) files.push({ url: source.url, hits });
    hitCount += hits.length;
    if (hitCount >= MAX_SOURCE_HITS) return { files, hitCount, isTruncated: true };
  }

  return { files, hitCount, isTruncated: false };
}

export function hitRows(files: readonly SourceHits[]): HitRow[] {
  return files.flatMap(({ url, hits }) => [
    { type: 'file' as const, url, count: hits.length },
    ...hits.map((hit) => ({ type: 'hit' as const, url, hit })),
  ]);
}
