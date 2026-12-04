import { cn } from 'cn';
import { Ellipsis, FileSearch, type LucideIcon, TextSearch } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useRef, useState } from 'react';
import { FileScopeChip, FileScopeFields } from '@/components/FileScopeFields.tsx';
import { SearchInput } from '@/components/SearchInput.tsx';
import type { SidePanel } from '@/components/side-panel.ts';
import { Button } from '@/components/ui/button.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { LOCALE } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { EVERY_FILE, type FileScope, isScoped } from '@/lib/file-scope.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { EditedFiles, type EditedFilesProps } from './EditedFiles.tsx';
import { FileList } from './FileList.tsx';
import { isHiddenByFilter } from './file-rows.ts';
import { PANEL_CARD, PANEL_CONTENT, PANEL_FIELD, PANEL_HEADER } from './panel-classes.ts';
import { SourceSearchBar, type SourceSearchBarProps } from './SourceSearchBar.tsx';
import { isLibrarySource, type Source } from './scripts.ts';
import { SEARCH_TARGETS, type SearchTarget, type SourceSearch } from './search-sources.ts';

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  revealKey: number;
  panel: SidePanel;
  searchBar: SourceSearchBarProps;
  scope: FileScope;
  onScopeChange: (scope: FileScope) => void;
  search: SourceSearch | undefined;
  edited: Omit<EditedFilesProps, 'onPick'>;
  onPick: (url: string, line: number | undefined) => void;
  onPickPinned: (url: string) => void;
};

const PANEL_TITLES = {
  files: 'debugger.files.label',
  search: 'debugger.codeSearch.tab',
  edited: 'debugger.edited.tab',
} as const satisfies Record<SidePanel, string>;

const isFindKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'f';

/**
 * The panel the activity bar opened, under a header as tall as the other columns' tabs, so the three line up.
 */
export function SourceList({ sources, panel, search, edited, ...props }: SourceListProps) {
  const { t } = useTranslation();
  const fileCount = [...sources.keys()].filter((url) => !isLibrarySource(url)).length;
  const panels: Record<SidePanel, ReactNode> = {
    files: (
      <FilesTab
        sources={sources}
        shownUrl={props.shownUrl}
        revealKey={props.revealKey}
        onPick={(url) => props.onPick(url, undefined)}
        onPickPinned={props.onPickPinned}
      />
    ),
    search: <SearchTab search={search} {...props} />,
    edited: <EditedFiles {...edited} onPick={props.onPick} />,
  };

  return (
    <section aria-label={t(PANEL_TITLES[panel])} className={PANEL_CARD}>
      <header className={PANEL_HEADER}>
        <h2 className="truncate font-medium">{t(PANEL_TITLES[panel])}</h2>
        {panel === 'files' && (
          <span
            title={t('debugger.files.tabTitle', { count: fileCount })}
            className="ml-auto text-muted-foreground tabular-nums"
          >
            {fileCount.toLocaleString(LOCALE)}
          </span>
        )}
      </header>
      <div className={PANEL_CONTENT}>{panels[panel]}</div>
    </section>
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
    <div onKeyDownCapture={selectOnFindKey} className="contents">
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
    </div>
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
      <TargetChoice target={searchBar.target} />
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

const TARGET_ICONS: Readonly<Record<SearchTarget, LucideIcon>> = { content: TextSearch, name: FileSearch };

function TargetChoice({ target }: Pick<SourceSearchBarProps, 'target'>) {
  const { t } = useTranslation();

  function change(value: string) {
    const picked = SEARCH_TARGETS.find((option) => option === value);

    if (picked !== undefined) target.onChange(picked);
  }

  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      value={target.value}
      onValueChange={change}
      aria-label={t('debugger.codeSearch.targets.label')}
      className="w-full"
    >
      {SEARCH_TARGETS.map((option) => {
        const Icon = TARGET_ICONS[option];

        return (
          <ToggleGroupItem key={option} value={option} className="flex-1 data-[state=on]:bg-selected">
            <Icon aria-hidden />
            {t(`debugger.codeSearch.targets.${option}`)}
          </ToggleGroupItem>
        );
      })}
    </ToggleGroup>
  );
}
