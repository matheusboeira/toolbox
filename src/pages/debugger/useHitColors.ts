import { useEffect, useEffectEvent, useState } from 'react';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { syntaxLanguage } from '@/lib/syntax-language.ts';
import type { SyntaxRequest, SyntaxResponse } from '../search/syntax-worker.ts';
import type { SourceHits } from './search-sources.ts';

type Colored = { requestKey: string; colors: ReadonlyMap<string, SyntaxToken[]> };

export const hitKey = (url: string, line: number): string => `${url}\n${line}`;

/**
 * Each line is colored on its own: joined, a backtick or comment left open on one hit would color the hits after it.
 * The colors arrive together, so the list renders once rather than once per line.
 */
export function useHitColors(files: readonly SourceHits[]): ReadonlyMap<string, SyntaxToken[]> | undefined {
  const [worker, setWorker] = useState<Worker>();
  const [colored, setColored] = useState<Colored>();
  const requests = files.flatMap(({ url, hits }) => {
    const language = syntaxLanguage(url.replace(/[?#].*$/, ''));

    return language === undefined ? [] : hits.map((hit) => ({ key: hitKey(url, hit.line), language, code: hit.text }));
  });
  const requestKey = requests.map((request) => `${request.key}\n${request.code}`).join('\n\n');
  const currentRequests = useEffectEvent(() => requests);

  useEffect(() => {
    const created = new Worker(new URL('../search/syntax-worker.ts', import.meta.url), { type: 'module' });

    setWorker(created);

    return () => created.terminate();
  }, []);

  useEffect(() => {
    const pending = currentRequests();
    if (worker === undefined || pending.length === 0) return;

    const batch = crypto.randomUUID();
    const keys = new Map(pending.map((request, index) => [`${batch}:${index}`, request.key]));
    const colors = new Map<string, SyntaxToken[]>();
    let waiting = pending.length;

    function receive(event: MessageEvent<SyntaxResponse>) {
      const key = keys.get(event.data.id);
      if (key === undefined) return;

      const tokens = event.data.lines?.[0];
      if (tokens !== undefined) colors.set(key, tokens);
      waiting -= 1;
      if (waiting === 0) setColored({ requestKey, colors });
    }

    worker.addEventListener('message', receive);
    pending.forEach((request, index) => {
      const message: SyntaxRequest = { id: `${batch}:${index}`, language: request.language, code: request.code };
      worker.postMessage(message);
    });

    return () => worker.removeEventListener('message', receive);
  }, [worker, requestKey]);

  return colored?.requestKey === requestKey ? colored.colors : undefined;
}
