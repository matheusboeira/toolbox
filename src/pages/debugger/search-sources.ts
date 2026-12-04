import type { ContentOptions } from '@/api/search.ts';
import { type FileScope, globsOf } from '@/lib/file-scope.ts';
import { isHiddenByFilter, isInternalSource } from './file-rows.ts';
import { isLibrarySource, pathOf, type Source } from './scripts.ts';

export const MAX_SOURCE_HITS = 150;

export const SEARCH_TARGETS = ['content', 'name'] as const;

export const PLAIN_TEXT: ContentOptions = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

/**
 * `line` counts from 0; `text` is the line without its indentation, and `ranges` are offsets in that text.
 */
export type SourceHit = { line: number; text: string; ranges: [number, number][] };

/**
 * `diskPath` is set for a file found in the project folder that the page has not loaded yet.
 */
export type SourceHits = { url: string; hits: SourceHit[]; diskPath: string | undefined };

/**
 * `isInvalidPattern` is set when the query is a regular expression that does not compile.
 */
export type SourceSearch = {
  query: string;
  files: SourceHits[];
  hitCount: number;
  isTruncated: boolean;
  isInvalidPattern: boolean;
};

export type HitRow =
  | { type: 'file'; url: string; count: number; firstLine: number; isOpen: boolean; isOnDisk: boolean }
  | { type: 'hit'; url: string; hit: SourceHit };

function unindented(text: string, ranges: readonly [number, number][]): Pick<SourceHit, 'text' | 'ranges'> {
  const trimmed = text.trimStart();
  const indent = text.length - trimmed.length;

  return { text: trimmed, ranges: ranges.map(([start, end]) => [start - indent, end - indent]) };
}

/**
 * The match the project folder search makes too: `isWholeWord` wants no word character on either side.
 */
export function textPattern(query: string, { isCaseSensitive, isWholeWord, isRegex }: ContentOptions) {
  const wanted = query.trim();
  if (wanted === '') return undefined;

  const text = isRegex ? wanted : wanted.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const bounded = isWholeWord ? `(?<!\\w)(?:${text})(?!\\w)` : text;

  try {
    return new RegExp(bounded, isCaseSensitive ? 'g' : 'gi');
  } catch {
    return undefined;
  }
}

export function rangesByLine(lines: readonly string[], pattern: RegExp | undefined): Map<number, [number, number][]> {
  const byLine = new Map<number, [number, number][]>();
  if (pattern === undefined) return byLine;

  for (const [line, text] of lines.entries()) {
    const ranges = [...text.matchAll(pattern)]
      .filter((match) => match[0] !== '')
      .map((match): [number, number] => [match.index, match.index + match[0].length]);

    if (ranges.length > 0) byLine.set(line, ranges);
  }

  return byLine;
}

function hitsIn(source: Source, pattern: RegExp): SourceHit[] {
  return [...rangesByLine(source.lines, pattern)].map(([line, ranges]) => ({
    line,
    ...unindented(source.lines[line] ?? '', ranges),
  }));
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

const matchersOf = (list: string): ((path: string) => boolean)[] => globsOf(list).map(globMatcher);

export function scopeMatcher({ include, exclude }: FileScope): (url: string) => boolean {
  const included = matchersOf(include);
  const excluded = matchersOf(exclude);

  return (url) => {
    const path = pathOf(url).replace(/^\/+/, '');

    return (
      (included.length === 0 || included.some((matches) => matches(path))) && !excluded.some((matches) => matches(path))
    );
  };
}

export type SourceQuery = { text: string; options: ContentOptions; scope: FileScope };

export function searchSources(sources: Iterable<Source>, query: SourceQuery): SourceSearch {
  const wanted = query.text.trim();
  const pattern = textPattern(wanted, query.options);
  const files: SourceHits[] = [];
  let hitCount = 0;
  const result = (isTruncated: boolean) => ({
    query: wanted,
    files,
    hitCount,
    isTruncated,
    isInvalidPattern: wanted !== '' && pattern === undefined,
  });

  if (pattern === undefined) return result(false);

  const isInScope = scopeMatcher(query.scope);
  const searched = [...sources]
    .filter((source) => !isLibrarySource(source.url) && isInScope(source.url))
    .sort((left, right) => left.url.localeCompare(right.url));

  for (const source of searched) {
    const hits = hitsIn(source, pattern).slice(0, MAX_SOURCE_HITS - hitCount);

    if (hits.length > 0) files.push({ url: source.url, hits, diskPath: undefined });
    hitCount += hits.length;
    if (hitCount >= MAX_SOURCE_HITS) return result(true);
  }

  return result(false);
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

/**
 * A file found by its name, without lines, is one result.
 */
export const resultCount = (files: readonly SourceHits[]): number =>
  files.reduce((sum, file) => sum + Math.max(file.hits.length, 1), 0);

/**
 * The page's own files whose path holds the query, as the files panel filters them.
 */
export function searchNames(sources: Iterable<Source>, query: SourceQuery): SourceSearch {
  const isInScope = scopeMatcher(query.scope);
  const files = [...sources]
    .map((source) => source.url)
    .filter((url) => !isLibrarySource(url) && !isInternalSource(url) && isInScope(url))
    .filter((url) => !isHiddenByFilter(query.text, url))
    .sort((left, right) => left.localeCompare(right))
    .map((url) => ({ url, hits: [], diskPath: undefined }));

  return { query: query.text.trim(), files, hitCount: files.length, isTruncated: false, isInvalidPattern: false };
}

export type SearchTarget = (typeof SEARCH_TARGETS)[number];
