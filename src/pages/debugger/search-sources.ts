import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { isLibrarySource, pathOf, type Source } from './scripts.ts';

export const MAX_SOURCE_HITS = 150;

/**
 * Comma-separated globs, as VS Code takes them: `*.css, src/components`. Empty includes every file.
 */
export type FileScope = { include: string; exclude: string };

export const EVERY_FILE: FileScope = { include: '', exclude: '' };

/**
 * `line` counts from 0; `text` is the line without its indentation, and `ranges` are offsets in that text.
 */
export type SourceHit = { line: number; text: string; ranges: [number, number][] };

/**
 * `diskPath` is set for a file found in the project folder that the page has not loaded yet.
 */
export type SourceHits = { url: string; hits: SourceHit[]; diskPath: string | undefined };

export type SourceSearch = { query: string; files: SourceHits[]; hitCount: number; isTruncated: boolean };

export type HitRow =
  | { type: 'file'; url: string; count: number; firstLine: number; isOpen: boolean; isOnDisk: boolean }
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

const WILDCARD_PATTERNS: Readonly<Record<string, string>> = {
  '**/': '(.*/)?',
  '**': '.*',
  '*': '[^/]*',
  '?': '[^/]',
};

function globPattern(glob: string): string {
  const escaped = glob.replace(/[.+^${}()|[\]\\]/g, '\\$&');

  return escaped.replace(/\*\*\/?|\*|\?/g, (wildcard) => WILDCARD_PATTERNS[wildcard] ?? wildcard);
}

/**
 * A glob without `/` matches any folder or file name in the path; one with `/` matches from the root, and a folder
 * matches everything inside it.
 */
function globMatcher(glob: string): (path: string) => boolean {
  const pattern = globPattern(glob.replace(/^\.?\/+|\/+$/g, ''));

  if (!glob.includes('/')) {
    const name = new RegExp(`^${pattern}$`, 'i');
    return (path) => path.split('/').some((part) => name.test(part));
  }
  const full = new RegExp(`^${pattern}(/.*)?$`, 'i');

  return (path) => full.test(path);
}

function globsOf(list: string): ((path: string) => boolean)[] {
  return list
    .split(',')
    .map((glob) => glob.trim())
    .filter((glob) => glob !== '')
    .map(globMatcher);
}

export function scopeMatcher({ include, exclude }: FileScope): (url: string) => boolean {
  const included = globsOf(include);
  const excluded = globsOf(exclude);

  return (url) => {
    const path = pathOf(url).replace(/^\/+/, '');

    return (
      (included.length === 0 || included.some((matches) => matches(path))) && !excluded.some((matches) => matches(path))
    );
  };
}

export function searchSources(sources: Iterable<Source>, query: string, scope: FileScope = EVERY_FILE): SourceSearch {
  const wanted = query.trim();
  const files: SourceHits[] = [];
  let hitCount = 0;

  if (wanted === '') return { query: wanted, files, hitCount, isTruncated: false };

  const isInScope = scopeMatcher(scope);
  const searched = [...sources]
    .filter((source) => !isLibrarySource(source.url) && isInScope(source.url))
    .sort((left, right) => left.url.localeCompare(right.url));

  for (const source of searched) {
    const hits = hitsIn(source, wanted).slice(0, MAX_SOURCE_HITS - hitCount);

    if (hits.length > 0) files.push({ url: source.url, hits, diskPath: undefined });
    hitCount += hits.length;
    if (hitCount >= MAX_SOURCE_HITS) return { query: wanted, files, hitCount, isTruncated: true };
  }

  return { query: wanted, files, hitCount, isTruncated: false };
}

/**
 * A collapsed file keeps its header, with the count, and hides its lines.
 */
export function hitRows(files: readonly SourceHits[], collapsedUrls: ReadonlySet<string>): HitRow[] {
  return files.flatMap(({ url, hits, diskPath }) => {
    const isOpen = !collapsedUrls.has(url);
    const firstLine = hits[0]?.line ?? 0;
    const header: HitRow = {
      type: 'file',
      url,
      count: hits.length,
      firstLine,
      isOpen,
      isOnDisk: diskPath !== undefined,
    };

    return [header, ...(isOpen ? hits.map((hit) => ({ type: 'hit' as const, url, hit })) : [])];
  });
}
