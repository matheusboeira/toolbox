import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import {
  type ContentOptions,
  type FoundFile,
  type SearchEvent,
  type SearchMode,
  type SearchRequest,
  startSearch,
} from '@/api/search.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';

type DiskSearch = { folder: string; query: string; options: ContentOptions; found: FoundFile[] };

const NOT_SEARCHED: FoundFile[] = [];

/**
 * An included glob keeps folders out of a name search.
 */
const FILTERS: Readonly<Record<SearchMode, string>> = { all: '*', apps: '', documents: '', content: '' };

type CollectorHandlers = { onDone: () => void; onFailed: (code: string) => void };

const collector =
  (found: FoundFile[], { onDone, onFailed }: CollectorHandlers) =>
  (event: SearchEvent) => {
    if (event.type === 'found') found.push(event);
    if (event.type === 'done') onDone();
    if (event.type === 'failed') onFailed(event.code);
  };

/**
 * The same match the browser-side search makes, over the project folder.
 * shortcut: it shares the Search page's cancellation, so typing here stops a search running there; give the debugger
 * its own generation if both are used at once.
 */
export function useDiskSearch(
  folder: string | undefined,
  query: string,
  options: ContentOptions,
  mode: SearchMode,
): FoundFile[] {
  const { t, errorText } = useTranslation();
  const [result, setResult] = useState<DiskSearch>();
  const text = query.trim();

  useEffect(() => {
    let isCurrent = true;
    if (folder === undefined || text === '') return;

    const found: FoundFile[] = [];
    const request: SearchRequest = { text, mode, roots: [folder], filter: FILTERS[mode], options };
    const showFailure = (error: unknown) =>
      toast.error(t('debugger.codeSearch.diskFailed'), { description: errorText(error) });

    const collect = collector(found, {
      onDone: () => setResult({ folder, query: text, options, found }),
      onFailed: showFailure,
    });

    startSearch(request, (event) => {
      if (isCurrent) collect(event);
    }).catch(showFailure);

    return () => {
      isCurrent = false;
    };
  }, [folder, text, options, mode, t, errorText]);

  const isCurrentResult =
    result !== undefined && result.folder === folder && result.query === text && result.options === options;

  return isCurrentResult ? result.found : NOT_SEARCHED;
}

const BY_NAME: ContentOptions = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

/**
 * Files of the project folder whose name holds the query.
 */
export const useDiskNames = (folder: string | undefined, query: string): FoundFile[] =>
  useDiskSearch(folder, query, BY_NAME, 'all');
