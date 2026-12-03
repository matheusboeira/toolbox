import { cn } from 'cn';
import { Ellipsis, Files, Search } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Input } from '@/components/ui/input.tsx';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { FileList } from './FileList.tsx';
import { PANEL_CARD, PANEL_CONTENT, PANEL_TAB, PANEL_TABS, TAB_COUNT } from './panel-classes.ts';
import { SourceSearchBar, type SourceSearchBarProps } from './SourceSearchBar.tsx';
import { isLibrarySource, type Source } from './scripts.ts';
import type { FileScope, SourceSearch } from './search-sources.ts';

export const SOURCE_TABS = ['files', 'search'] as const;

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  tab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  searchBar: SourceSearchBarProps;
  scope: FileScope;
  onScopeChange: (scope: FileScope) => void;
  search: SourceSearch | undefined;
  onPick: (url: string, line: number | undefined) => void;
};

const isFindKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'f';

export function SourceList({ sources, tab, onTabChange, search, ...props }: SourceListProps) {
  const { t } = useTranslation();
  const fileCount = [...sources.keys()].filter((url) => !isLibrarySource(url)).length;

  return (
    <Tabs
      value={tab}
      onValueChange={(value) => onTabChange(SOURCE_TABS.find((known) => known === value) ?? 'files')}
      className={PANEL_CARD}
    >
      <TabsList variant="line" className={PANEL_TABS}>
        <TabsTrigger
          value="files"
          className={PANEL_TAB}
          title={t('debugger.files.tabTitle', { count: fileCount })}
          aria-label={t('debugger.files.label')}
        >
          <Files aria-hidden className="size-[18px]" />
        </TabsTrigger>
        <TabsTrigger
          value="search"
          className={PANEL_TAB}
          title={t('debugger.codeSearch.tabTitle')}
          aria-label={t('debugger.codeSearch.tab')}
        >
          <Search aria-hidden className="size-[18px]" />
          {search !== undefined && (
            <span className={cn(TAB_COUNT, 'bg-primary text-primary-foreground')}>{search.hitCount}</span>
          )}
        </TabsTrigger>
      </TabsList>
      <FilesTab sources={sources} shownUrl={props.shownUrl} onPick={(url) => props.onPick(url, undefined)} />
      <TabsContent value="search" className={PANEL_CONTENT}>
        <SearchTab search={search} {...props} />
      </TabsContent>
    </Tabs>
  );
}

type FilesTabProps = Pick<SourceListProps, 'sources' | 'shownUrl'> & { onPick: (url: string) => void };

/**
 * Ctrl+F inside the card selects the name filter instead of opening the find bar of the code.
 */
function FilesTab({ sources, shownUrl, onPick }: FilesTabProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const inputRef = useRef<HTMLInputElement>(null);

  function selectOnFindKey(event: KeyboardEvent) {
    if (!isFindKey(event)) return;

    event.preventDefault();
    event.stopPropagation();
    inputRef.current?.select();
  }

  return (
    <TabsContent value="files" onKeyDownCapture={selectOnFindKey} className={PANEL_CONTENT}>
      <Input
        ref={inputRef}
        type="search"
        value={filter}
        onChange={(event) => setFilter(event.target.value)}
        placeholder={t('debugger.files.filter')}
        aria-label={t('debugger.files.filter')}
        spellCheck={false}
        className="h-8"
      />
      <FileList sources={sources} filter={filter} shownUrl={shownUrl} onPick={onPick} />
    </TabsContent>
  );
}

type SearchTabProps = Pick<SourceListProps, 'searchBar' | 'scope' | 'onScopeChange' | 'search' | 'onPick'>;

function SearchTab({ searchBar, scope, onScopeChange, search, onPick }: SearchTabProps) {
  const { t } = useTranslation();
  const [isScopeShown, setIsScopeShown] = useState(scope.include !== '' || scope.exclude !== '');

  return (
    <>
      <div className="flex items-center gap-1">
        <div className="min-w-0 flex-1">
          <SourceSearchBar {...searchBar} />
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-expanded={isScopeShown}
          aria-label={t('debugger.codeSearch.scope')}
          title={t('debugger.codeSearch.scope')}
          onClick={() => setIsScopeShown(!isScopeShown)}
          className={cn(isScopeShown && 'bg-accent')}
        >
          <Ellipsis aria-hidden />
        </Button>
      </div>
      {isScopeShown && <ScopeFields scope={scope} onScopeChange={onScopeChange} />}
      {search === undefined ? (
        <p className="px-1 text-muted-foreground text-xs">{t('debugger.codeSearch.hint')}</p>
      ) : (
        <CodeSearch search={search} onPick={onPick} />
      )}
    </>
  );
}

type ScopeFieldsProps = Pick<SourceListProps, 'scope' | 'onScopeChange'>;

const SCOPE_FIELDS = ['include', 'exclude'] as const;

function ScopeFields({ scope, onScopeChange }: ScopeFieldsProps) {
  const { t } = useTranslation();

  return SCOPE_FIELDS.map((field) => (
    <div key={field} className="flex flex-col gap-1 px-0.5">
      <label htmlFor={`scope-${field}`} className="text-muted-foreground text-xs">
        {t(`debugger.codeSearch.${field}`)}
      </label>
      <Input
        id={`scope-${field}`}
        type="search"
        value={scope[field]}
        onChange={(event) => onScopeChange({ ...scope, [field]: event.target.value })}
        placeholder={t(`debugger.codeSearch.${field}Placeholder`)}
        spellCheck={false}
        autoComplete="off"
        className="h-8 font-mono"
      />
    </div>
  ));
}

export type SourceTab = (typeof SOURCE_TABS)[number];
