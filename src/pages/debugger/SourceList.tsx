import { useState } from 'react';
import { Input } from '@/components/ui/input.tsx';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { FileList } from './FileList.tsx';
import { SourceSearchBar, type SourceSearchBarProps } from './SourceSearchBar.tsx';
import { isLibrarySource, type Source } from './scripts.ts';
import type { SourceSearch } from './search-sources.ts';

export const SOURCE_TABS = ['files', 'search'] as const;

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  tab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  searchBar: SourceSearchBarProps;
  search: SourceSearch | undefined;
  onPick: (url: string, line: number | undefined) => void;
};

const CARD = 'flex min-h-0 flex-1 flex-col gap-2 rounded-xl border bg-card p-2';

/**
 * Each tab has its own field: Files filters names, Search looks inside the code.
 */
export function SourceList({ sources, shownUrl, tab, onTabChange, searchBar, search, onPick }: SourceListProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const fileCount = [...sources.keys()].filter((url) => !isLibrarySource(url)).length;

  return (
    <Tabs
      value={tab}
      onValueChange={(value) => onTabChange(SOURCE_TABS.find((known) => known === value) ?? 'files')}
      className="flex min-h-0 flex-col gap-2"
    >
      <TabsList className="w-full">
        <TabsTrigger value="files">
          {t('debugger.files.label')}
          <span className="text-muted-foreground text-xs tabular-nums">{fileCount}</span>
        </TabsTrigger>
        <TabsTrigger value="search" title={t('debugger.codeSearch.tabTitle')}>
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
      <TabsContent value="search" className={CARD}>
        <SourceSearchBar {...searchBar} />
        {search === undefined ? (
          <p className="px-1 text-muted-foreground text-xs">{t('debugger.codeSearch.hint')}</p>
        ) : (
          <CodeSearch search={search} onPick={onPick} />
        )}
      </TabsContent>
    </Tabs>
  );
}

export type SourceTab = (typeof SOURCE_TABS)[number];
