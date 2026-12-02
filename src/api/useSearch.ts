import { useEffect, useState } from 'react';
import { type FoundFile, type SearchRequest, type SearchSummary, startSearch } from './search.ts';

const FLUSH_MILLISECONDS = 50;

export type SearchState = {
  files: FoundFile[];
  summary: SearchSummary | undefined;
  error: string | undefined;
  isSearching: boolean;
};

const IDLE: SearchState = { files: [], summary: undefined, error: undefined, isSearching: false };

export function useSearch(request: SearchRequest): SearchState {
  const [state, setState] = useState<SearchState>(IDLE);
  const { text, mode, roots, filter, options } = request;
  const rootsKey = roots.join('\n');
  const { isCaseSensitive, isWholeWord, isRegex } = options;

  useEffect(() => {
    const searched = {
      text,
      mode,
      roots: rootsKey ? rootsKey.split('\n') : [],
      filter,
      options: { isCaseSensitive, isWholeWord, isRegex },
    };
    let pending: FoundFile[] = [];
    let isCurrent = true;

    if (!searched.text.trim() || searched.roots.length === 0) {
      setState(IDLE);
      return;
    }

    setState({ ...IDLE, isSearching: true });

    const flush = () => {
      if (!isCurrent || pending.length === 0) return;
      const batch = pending;

      pending = [];
      setState((current) => ({ ...current, files: [...current.files, ...batch] }));
    };
    const timer = setInterval(flush, FLUSH_MILLISECONDS);

    startSearch(searched, (event) => {
      if (!isCurrent) return;

      if (event.type === 'found') {
        pending.push(event);
        return;
      }

      flush();
      clearInterval(timer);
      setState((current) => ({
        ...current,
        isSearching: false,
        summary: event.type === 'done' ? event : undefined,
        error: event.type === 'failed' ? event.code : undefined,
      }));
    }).catch((error: unknown) => {
      if (isCurrent) setState({ ...IDLE, error: String(error) });
    });

    return () => {
      isCurrent = false;
      clearInterval(timer);
    };
  }, [text, mode, rootsKey, filter, isCaseSensitive, isWholeWord, isRegex]);

  return state;
}
