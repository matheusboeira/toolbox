import { useEffect } from 'react';
import { toast } from 'sonner';
import type { FoundFile, SearchMode } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isOneOf } from '@/lib/stored-value.ts';
import { type ProjectPlace, withDiskHits } from './disk-hits.ts';
import type { Source } from './scripts.ts';
import {
  SEARCH_TARGETS,
  type SearchTarget,
  type SourceQuery,
  type SourceSearch,
  scopeMatcher,
  searchNames,
  searchSources,
  textPattern,
} from './search-sources.ts';

export type TargetedQuery = SourceQuery & { target: SearchTarget };

export const NO_DISK = { project: undefined, found: [] };

const PAGE_SEARCHES: Readonly<Record<SearchTarget, (sources: Iterable<Source>, query: SourceQuery) => SourceSearch>> = {
  content: searchSources,
  name: searchNames,
};

/**
 * An included glob keeps folders out of a name search.
 */
const FOLDER_SEARCHES: Readonly<Record<SearchTarget, { mode: SearchMode; filter: string }>> = {
  content: { mode: 'content', filter: '' },
  name: { mode: 'all', filter: '*' },
};

/**
 * Undefined while there is no query, so nothing counts zero results before a search has run.
 */
export function settledSearch(
  sources: ReadonlyMap<string, Source>,
  query: TargetedQuery,
  disk: { project: ProjectPlace | undefined; found: readonly FoundFile[] },
): SourceSearch | undefined {
  if (query.text.trim() === '') return undefined;

  const search = PAGE_SEARCHES[query.target](sources.values(), query);
  if (disk.project === undefined) return search;

  const context = { sources: sources.values(), isInScope: scopeMatcher(query.scope) };

  return withDiskHits(search, disk.found, disk.project, context);
}

/**
 * A regular expression that does not compile searches no folder; a name search takes the text as it is.
 */
function folderText({ text, options, target }: TargetedQuery): string {
  if (target === 'name') return text;

  return textPattern(text, options) === undefined ? '' : text;
}

/**
 * The page's files, searched in the browser, and the project folder's, for the files the page has not loaded.
 */
export function useCodeSearch(
  sources: ReadonlyMap<string, Source>,
  query: SourceQuery,
  project: ProjectPlace | undefined,
) {
  const { t, errorText } = useTranslation();
  const [target, setTarget] = useStoredValue<SearchTarget>(
    'toolbox.debugger.search.target',
    'content',
    isOneOf(SEARCH_TARGETS),
  );
  const targeted = { ...query, target };
  const disk = useSearch({
    text: folderText(targeted),
    ...FOLDER_SEARCHES[target],
    roots: project === undefined ? [] : [project.folder],
    options: query.options,
  });
  const search = settledSearch(sources, targeted, { project, found: disk.files });

  useEffect(() => {
    if (disk.error !== undefined)
      toast.error(t('debugger.codeSearch.diskFailed'), { description: errorText(disk.error) });
  }, [disk.error, t, errorText]);

  return {
    pattern: target === 'content' ? textPattern(query.text, query.options) : undefined,
    search,
    target: { value: target, onChange: setTarget },
    hitCount: search !== undefined && search.hitCount > 0 ? search.hitCount : undefined,
  };
}
