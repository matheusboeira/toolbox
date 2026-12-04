import { useEffect } from 'react';
import { toast } from 'sonner';
import type { FoundFile } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isBoolean } from '@/lib/stored-value.ts';
import { useSearchRoots } from '../search/useSearchRoots.ts';
import { type ProjectPlace, withDiskHits } from './disk-hits.ts';
import type { Source } from './scripts.ts';
import {
  type SourceHits,
  type SourceQuery,
  type SourceSearch,
  scopeMatcher,
  searchSources,
  textPattern,
} from './search-sources.ts';
import { searchRoots, systemHits } from './system-files.ts';

/**
 * The hits in the Search page's folders, outside the project folder.
 */
export type SystemHits = { files: SourceHits[]; hitCount: number; isSearching: boolean; isTruncated: boolean };

export type SystemSearch = {
  folders: readonly string[];
  isOn: boolean;
  onIsOnChange: (isOn: boolean) => void;
  hits: SystemHits | undefined;
};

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
 * One folder search covers the project folder and the system folders, since starting another search stops the last.
 */
export function useCodeSearch(
  sources: ReadonlyMap<string, Source>,
  query: SourceQuery,
  project: ProjectPlace | undefined,
) {
  const { t, errorText } = useTranslation();
  const [isOn, setIsOn] = useStoredValue('toolbox.debugger.search.isSystemSearched', false, isBoolean);
  const folders = useSearchRoots().searched;
  const pattern = textPattern(query.text, query.options);
  const disk = useSearch({
    text: pattern === undefined ? '' : query.text,
    mode: 'content',
    roots: searchRoots(project?.folder, isOn ? folders : []),
    filter: '',
    options: query.options,
  });
  const search = settledSearch(sources, query, { project, found: disk.files });

  useEffect(() => {
    if (disk.error !== undefined)
      toast.error(t('debugger.codeSearch.diskFailed'), { description: errorText(disk.error) });
  }, [disk.error, t, errorText]);

  const files = systemHits(disk.files, project?.folder, scopeMatcher(query.scope));
  const hits: SystemHits | undefined =
    isOn && search !== undefined
      ? {
          files,
          hitCount: files.reduce((sum, file) => sum + file.hits.length, 0),
          isSearching: disk.isSearching,
          isTruncated: disk.summary?.isTruncated === true,
        }
      : undefined;
  const system: SystemSearch = { folders, isOn, onIsOnChange: setIsOn, hits };

  const hitCount = (search?.hitCount ?? 0) + (hits?.hitCount ?? 0);

  return { pattern, search, system, hitCount: hitCount > 0 ? hitCount : undefined };
}
