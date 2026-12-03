import { cn } from 'cn';
import { Ellipsis, Files, Pencil, Search } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { FileScopeChip, FileScopeFields } from '@/components/FileScopeFields.tsx';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { EVERY_FILE, type FileScope, isScoped } from '@/lib/file-scope.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { EditedFiles, type EditedFilesProps } from './EditedFiles.tsx';
import { FileList } from './FileList.tsx';
import { isHiddenByFilter } from './file-rows.ts';
import { PANEL_CARD, PANEL_CONTENT, PANEL_FIELD, PANEL_TAB, PANEL_TABS, TAB_COUNT } from './panel-classes.ts';
import { SourceSearchBar, type SourceSearchBarProps } from './SourceSearchBar.tsx';
import { isLibrarySource, type Source } from './scripts.ts';
import type { SourceSearch } from './search-sources.ts';

export const SOURCE_TABS = ['files', 'search', 'edited'] as const;

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  revealKey: number;
  tab: SourceTab;
  onTabChange: (tab: SourceTab) => void;
  searchBar: SourceSearchBarProps;
  scope: FileScope;
  onScopeChange: (scope: FileScope) => void;
  search: SourceSearch | undefined;
  edited: Omit<EditedFilesProps, 'onPick'>;
  onPick: (url: string, line: number | undefined) => void;
  onPickPinned: (url: string) => void;
};

const isFindKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'f';

export function SourceList({ sources, tab, onTabChange, search, edited, ...props }: SourceListProps) {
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
        <TabsTrigger
          value="edited"
          className={PANEL_TAB}
          title={t('debugger.edited.tabTitle')}
          aria-label={t('debugger.edited.tab')}
        >
          <Pencil aria-hidden className="size-[18px]" />
          {edited.files.length > 0 && (
            <span className={cn(TAB_COUNT, 'bg-edited text-background')}>{edited.files.length}</span>
          )}
        </TabsTrigger>
      </TabsList>
      <FilesTab
        sources={sources}
        shownUrl={props.shownUrl}
        revealKey={props.revealKey}
        onPick={(url) => props.onPick(url, undefined)}
        onPickPinned={props.onPickPinned}
      />
      <TabsContent value="search" className={PANEL_CONTENT}>
        <SearchTab search={search} {...props} />
      </TabsContent>
      <TabsContent value="edited" className={PANEL_CONTENT}>
        <EditedFiles {...edited} onPick={props.onPick} />
      </TabsContent>
    </Tabs>
  );
}

type FilesTabProps = Pick<SourceListProps, 'sources' | 'shownUrl' | 'revealKey' | 'onPickPinned'> & {
  onPick: (url: string) => void;
};

/**
 * Ctrl+F inside the card selects the name filter instead of opening the find bar of the code. Asked to reveal the
 * shown file, the filter clears if it hides that file.
 */
function FilesTab({ sources, shownUrl, revealKey, onPick, onPickPinned }: FilesTabProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const [seenRevealKey, setSeenRevealKey] = useState(revealKey);

  if (revealKey !== seenRevealKey) {
    setSeenRevealKey(revealKey);
    if (shownUrl !== undefined && isHiddenByFilter(filter, shownUrl)) setFilter('');
  }
  const inputRef = useRef<HTMLInputElement>(null);

  function selectOnFindKey(event: KeyboardEvent) {
    if (!isFindKey(event)) return;

    event.preventDefault();
    event.stopPropagation();
    inputRef.current?.select();
  }

  return (
    <TabsContent value="files" onKeyDownCapture={selectOnFindKey} className={PANEL_CONTENT}>
      <SearchInput
        ref={inputRef}
        value={filter}
        onValueChange={setFilter}
        placeholder={t('debugger.files.filter')}
        aria-label={t('debugger.files.filter')}
        className={PANEL_FIELD}
      />
      <FileList
        sources={sources}
        filter={filter}
        shownUrl={shownUrl}
        revealKey={revealKey}
        onPick={onPick}
        onPickPinned={onPickPinned}
      />
    </TabsContent>
  );
}

type SearchTabProps = Pick<SourceListProps, 'searchBar' | 'scope' | 'onScopeChange' | 'search' | 'onPick'>;

function SearchTab({ searchBar, scope, onScopeChange, search, onPick }: SearchTabProps) {
  const { t } = useTranslation();
  const [isScopeShown, setIsScopeShown] = useState(isScoped(scope));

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
          className={cn(isScopeShown && 'bg-accent', isScoped(scope) && 'text-primary-ink')}
        >
          <Ellipsis aria-hidden />
        </Button>
      </div>
      {isScopeShown && <FileScopeFields scope={scope} onScopeChange={onScopeChange} fieldClassName={PANEL_FIELD} />}
      {!isScopeShown && isScoped(scope) && (
        <FileScopeChip scope={scope} onOpen={() => setIsScopeShown(true)} onClear={() => onScopeChange(EVERY_FILE)} />
      )}
      {search === undefined ? (
        <p className="px-1 text-muted-foreground text-xs">{t('debugger.codeSearch.hint')}</p>
      ) : (
        <CodeSearch search={search} onPick={onPick} />
      )}
    </>
  );
}

export type SourceTab = (typeof SOURCE_TABS)[number];
