import { useEffect, useState } from 'react';
import type { SyntaxToken } from '@/lib/highlight.ts';
import type { SyntaxRequest, SyntaxResponse } from './syntax-worker.ts';

type Colored = { path: string; lines: SyntaxToken[][] };

export function useSyntaxColors(path: string | undefined, lines: readonly string[] | undefined) {
  const [worker, setWorker] = useState<Worker>();
  const [colored, setColored] = useState<Colored>();

  useEffect(() => {
    const created = new Worker(new URL('./syntax-worker.ts', import.meta.url), { type: 'module' });

    setWorker(created);

    return () => created.terminate();
  }, []);

  useEffect(() => {
    if (worker === undefined || path === undefined || lines === undefined) return;

    const id = crypto.randomUUID();
    const request: SyntaxRequest = { id, fileName: path, lines };

    function receive(event: MessageEvent<SyntaxResponse>) {
      if (event.data.id !== id || event.data.lines === undefined || path === undefined) return;

      setColored({ path, lines: event.data.lines });
    }

    worker.addEventListener('message', receive);
    worker.postMessage(request);

    return () => worker.removeEventListener('message', receive);
  }, [worker, path, lines]);

  return colored?.path === path ? colored?.lines : undefined;
}
