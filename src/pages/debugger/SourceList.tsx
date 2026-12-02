import { useState } from 'react';
import { Input } from '@/components/ui/input.tsx';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { FileList } from './FileList.tsx';
import { isLibrarySource, type Source } from './scripts.ts';
import type { SourceSearch } from './search-sources.ts';

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  isFilesOpen: boolean;
  query: string;
  search: SourceSearch | undefined;
  onPick: (url: string, line: number | undefined) => void;
};

const SOURCE_TABS = ['files', 'results'] as const;

const CARD = 'flex min-h-0 flex-1 flex-col gap-2 rounded-xl border bg-card p-2';

/**
 * A new query opens the results and an empty one the files; a tab picked by hand stays until the query changes.
 */
export function SourceList({ sources, shownUrl, isFilesOpen, query, search, onPick }: SourceListProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const hasQuery = query.trim() !== '';
  const [tab, setTab] = useState<SourceTab>(hasQuery ? 'results' : 'files');
  const [tabQuery, setTabQuery] = useState(query);
  const fileCount = [...sources.keys()].filter((url) => !isLibrarySource(url)).length;

  if (query !== tabQuery) {
    setTabQuery(query);
    setTab(hasQuery ? 'results' : 'files');
  }

  if (!isFilesOpen) {
    return (
      <section aria-label={t('debugger.codeSearch.results')} className={CARD}>
        {search !== undefined && <CodeSearch search={search} onPick={onPick} />}
      </section>
    );
  }

  return (
    <Tabs
      value={hasQuery ? tab : 'files'}
      onValueChange={(value) => setTab(SOURCE_TABS.find((known) => known === value) ?? 'files')}
      className="flex min-h-0 flex-col gap-2"
    >
      <TabsList className="w-full">
        <TabsTrigger value="files">
          {t('debugger.files.label')}
          <span className="text-muted-foreground text-xs tabular-nums">{fileCount}</span>
        </TabsTrigger>
        <TabsTrigger value="results" disabled={!hasQuery}>
          {t('debugger.codeSearch.tab')}
          {search !== undefined && (
            <span className="text-muted-foreground text-xs tabular-nums">{search.hitCount}</span>
          )}
        </TabsTrigger>
      </TabsList>
      <TabsContent value="files" className={CARD}>
        <Input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder={t('debugger.files.filter')}
          aria-label={t('debugger.files.filter')}
          spellCheck={false}
          className="h-8"
        />
        <FileList sources={sources} filter={filter} shownUrl={shownUrl} onPick={(url) => onPick(url, undefined)} />
      </TabsContent>
      <TabsContent value="results" className={CARD}>
        {search !== undefined && <CodeSearch search={search} onPick={onPick} />}
      </TabsContent>
    </Tabs>
  );
}

type SourceTab = (typeof SOURCE_TABS)[number];
