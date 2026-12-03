import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { type FoundFile, type SearchEvent, type SearchRequest, startSearch } from '@/api/search.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';

const LITERAL_TEXT = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

type DiskSearch = { folder: string; query: string; found: FoundFile[] };

const NOT_SEARCHED: FoundFile[] = [];

type CollectorHandlers = { onDone: () => void; onFailed: (code: string) => void };

const collector =
  (found: FoundFile[], { onDone, onFailed }: CollectorHandlers) =>
  (event: SearchEvent) => {
    if (event.type === 'found') found.push(event);
    if (event.type === 'done') onDone();
    if (event.type === 'failed') onFailed(event.code);
  };

/**
 * The same plain, case-blind match the browser-side search makes, over the project folder.
 * shortcut: it shares the Search page's cancellation, so typing here stops a search running there; give the debugger
 * its own generation if both are used at once.
 */
export function useDiskSearch(folder: string | undefined, query: string): FoundFile[] {
  const { t, errorText } = useTranslation();
  const [result, setResult] = useState<DiskSearch>();
  const text = query.trim();

  useEffect(() => {
    let isCurrent = true;
    if (folder === undefined || text === '') return;

    const found: FoundFile[] = [];
    const request: SearchRequest = { text, mode: 'content', roots: [folder], filter: '', options: LITERAL_TEXT };
    const showFailure = (error: unknown) =>
      toast.error(t('debugger.codeSearch.diskFailed'), { description: errorText(error) });

    const collect = collector(found, {
      onDone: () => setResult({ folder, query: text, found }),
      onFailed: showFailure,
    });

    startSearch(request, (event) => {
      if (isCurrent) collect(event);
    }).catch(showFailure);

    return () => {
      isCurrent = false;
    };
  }, [folder, text, t, errorText]);

  const isCurrentResult = result !== undefined && result.folder === folder && result.query === text;

  return isCurrentResult ? result.found : NOT_SEARCHED;
}
