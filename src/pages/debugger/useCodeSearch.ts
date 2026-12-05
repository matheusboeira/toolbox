import { useEffect } from 'react';
import { toast } from 'sonner';
import type { FoundFile } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type ProjectPlace, withDiskHits } from './disk-hits.ts';
import type { Source } from './scripts.ts';
import { type SourceQuery, type SourceSearch, scopeMatcher, searchSources, textPattern } from './search-sources.ts';

export const NO_DISK = { project: undefined, found: [] };

/**
 * Undefined while there is no query, so nothing counts zero results before a search has run.
 */
export function settledSearch(
  sources: ReadonlyMap<string, Source>,
  query: SourceQuery,
  disk: { project: ProjectPlace | undefined; found: readonly FoundFile[] },
): SourceSearch | undefined {
  if (query.text.trim() === '') return undefined;

  const search = searchSources(sources.values(), query);
  if (disk.project === undefined) return search;

  const context = { sources: sources.values(), isInScope: scopeMatcher(query.scope) };

  return withDiskHits(search, disk.found, disk.project, context);
}

/**
 * A regular expression that does not compile searches no folder.
 */
const folderText = ({ text, options }: SourceQuery): string => (textPattern(text, options) === undefined ? '' : text);

/**
 * The page's files, searched in the browser, and the project folder's, for the files the page has not loaded.
 */
export function useCodeSearch(
  sources: ReadonlyMap<string, Source>,
  query: SourceQuery,
  project: ProjectPlace | undefined,
) {
  const { t, errorText } = useTranslation();
  const disk = useSearch({
    text: folderText(query),
    mode: 'content',
    filter: '',
    roots: project === undefined ? [] : [project.folder],
    options: query.options,
  });
  const search = settledSearch(sources, query, { project, found: disk.files });

  useEffect(() => {
    if (disk.error !== undefined)
      toast.error(t('debugger.codeSearch.diskFailed'), { description: errorText(disk.error) });
  }, [disk.error, t, errorText]);

  return {
    pattern: textPattern(query.text, query.options),
    search,
    hitCount: search !== undefined && search.hitCount > 0 ? search.hitCount : undefined,
  };
}
