import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { isLibrarySource, type Source } from './scripts.ts';

export const MAX_SOURCE_HITS = 150;

/**
 * `line` counts from 0; `text` is the line without its indentation, and `ranges` are offsets in that text.
 */
export type SourceHit = { line: number; text: string; ranges: [number, number][] };

export type SourceHits = { url: string; hits: SourceHit[] };

export type SourceSearch = { query: string; files: SourceHits[]; hitCount: number; isTruncated: boolean };

export type HitRow =
  | { type: 'file'; url: string; count: number; firstLine: number; isOpen: boolean }
  | { type: 'hit'; url: string; hit: SourceHit };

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

  if (wanted === '') return { query: wanted, files, hitCount, isTruncated: false };

  const searched = [...sources]
    .filter((source) => !isLibrarySource(source.url))
    .sort((left, right) => left.url.localeCompare(right.url));

  for (const source of searched) {
    const hits = hitsIn(source, wanted).slice(0, MAX_SOURCE_HITS - hitCount);

    if (hits.length > 0) files.push({ url: source.url, hits });
    hitCount += hits.length;
    if (hitCount >= MAX_SOURCE_HITS) return { query: wanted, files, hitCount, isTruncated: true };
  }

  return { query: wanted, files, hitCount, isTruncated: false };
}

/**
 * A collapsed file keeps its header, with the count, and hides its lines.
 */
export function hitRows(files: readonly SourceHits[], collapsedUrls: ReadonlySet<string>): HitRow[] {
  return files.flatMap(({ url, hits }) => {
    const isOpen = !collapsedUrls.has(url);
    const header: HitRow = { type: 'file', url, count: hits.length, firstLine: hits[0]?.line ?? 0, isOpen };

    return [header, ...(isOpen ? hits.map((hit) => ({ type: 'hit' as const, url, hit })) : [])];
  });
}
