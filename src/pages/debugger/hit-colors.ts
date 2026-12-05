import type { SyntaxToken } from '@/lib/highlight.ts';

export type HitRequest = { key: string; fileName: string; code: string };

/**
 * A line with no colors is cached as `undefined`, so it is not asked for again.
 */
export type ColorCache = ReadonlyMap<string, SyntaxToken[] | undefined>;

export const hitKey = (url: string, line: number): string => `${url}\n${line}`;

/**
 * The text is part of the key: an edited line needs new colors.
 */
export const cacheKey = (request: HitRequest): string => `${request.key}\n${request.code}`;

export const missingRequests = (requests: readonly HitRequest[], cache: ColorCache): HitRequest[] =>
  requests.filter((request) => !cache.has(cacheKey(request)));

export function hitColors(requests: readonly HitRequest[], cache: ColorCache): Map<string, SyntaxToken[]> {
  const colors = new Map<string, SyntaxToken[]>();

  for (const request of requests) {
    const tokens = cache.get(cacheKey(request));
    if (tokens !== undefined) colors.set(request.key, tokens);
  }
  return colors;
}

/**
 * Only the lines still in the results are kept, so the cache does not grow with every search.
 */
export function mergedCache(cache: ColorCache, received: ColorCache, shownKeys: ReadonlySet<string>): ColorCache {
  const kept = [...cache].filter(([key]) => shownKeys.has(key));

  return new Map([...kept, ...received]);
}
