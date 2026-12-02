import { useEffect, useState } from 'react';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { syntaxLanguage } from '@/lib/syntax-language.ts';
import type { SyntaxRequest, SyntaxResponse } from './syntax-worker.ts';

const MAX_COLORED_LINES = 3000;

type Colored = { path: string; lines: SyntaxToken[][] };

export function useSyntaxColors(path: string | undefined, lines: readonly string[] | undefined) {
  const [worker, setWorker] = useState<Worker>();
  const [colored, setColored] = useState<Colored>();
  const language = path === undefined ? undefined : syntaxLanguage(path);

  useEffect(() => {
    const created = new Worker(new URL('./syntax-worker.ts', import.meta.url), { type: 'module' });

    setWorker(created);

    return () => created.terminate();
  }, []);

  useEffect(() => {
    if (worker === undefined || path === undefined || lines === undefined || language === undefined) return;

    const id = crypto.randomUUID();
    const request: SyntaxRequest = { id, language, code: lines.slice(0, MAX_COLORED_LINES).join('\n') };

    function receive(event: MessageEvent<SyntaxResponse>) {
      if (event.data.id !== id || event.data.lines === undefined || path === undefined) return;

      setColored({ path, lines: event.data.lines });
    }

    worker.addEventListener('message', receive);
    worker.postMessage(request);

    return () => worker.removeEventListener('message', receive);
  }, [worker, path, lines, language]);

  return colored?.path === path ? colored?.lines : undefined;
}
