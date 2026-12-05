import { useEffect, useEffectEvent, useRef, useState } from 'react';
import type { SyntaxToken } from '@/lib/highlight.ts';
import type { SyntaxRequest, SyntaxResponse } from '../search/syntax-worker.ts';
import { type ColorCache, cacheKey, hitColors, hitKey, mergedCache, missingRequests } from './hit-colors.ts';
import type { SourceHits } from './search-sources.ts';

export { hitKey };

/**
 * Each line is colored on its own: joined, a backtick or comment left open on one hit would color the hits after it.
 * Lines keep their colors while more results stream in, and only the new ones go to the worker. The colors that
 * arrive are applied together, so the list renders once rather than once per line.
 */
export function useHitColors(files: readonly SourceHits[]): ReadonlyMap<string, SyntaxToken[]> {
  const [worker, setWorker] = useState<Worker>();
  const [cache, setCache] = useState<ColorCache>(new Map());
  const inFlight = useRef(new Set<string>());
  const requests = files.flatMap(({ url, hits }) => {
    const fileName = url.replace(/[?#].*$/, '');

    return hits.map((hit) => ({ key: hitKey(url, hit.line), fileName, code: hit.text }));
  });
  const missing = missingRequests(requests, cache);
  const missingKey = missing.map(cacheKey).join('\n\n');
  const currentMissing = useEffectEvent(() => missing);
  const shownKeys = useEffectEvent(() => new Set(requests.map(cacheKey)));

  useEffect(() => {
    const created = new Worker(new URL('../search/syntax-worker.ts', import.meta.url), { type: 'module' });
    const received = new Map<string, SyntaxToken[] | undefined>();
    const pending = inFlight.current;

    function receive(event: MessageEvent<SyntaxResponse>) {
      if (!pending.delete(event.data.id)) return;

      received.set(event.data.id, event.data.lines?.[0]);
      if (pending.size > 0) return;

      const batch = new Map(received);
      const keys = shownKeys();
      received.clear();
      setCache((current) => mergedCache(current, batch, keys));
    }

    created.addEventListener('message', receive);
    setWorker(created);

    return () => {
      created.terminate();
      pending.clear();
    };
  }, []);

  useEffect(() => {
    if (worker === undefined || missingKey === '') return;

    for (const request of currentMissing()) {
      const id = cacheKey(request);
      if (inFlight.current.has(id)) continue;

      inFlight.current.add(id);
      worker.postMessage({ id, fileName: request.fileName, lines: [request.code] } satisfies SyntaxRequest);
    }
  }, [worker, missingKey]);

  return hitColors(requests, cache);
}
