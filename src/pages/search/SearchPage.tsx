import { cn } from 'cn';
import { type CSSProperties, type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from 'react';
import { type ContentOptions, existingPaths, type FoundFile, SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { type SearchState, useSearch } from '@/api/useSearch.ts';
import { useIsPageActive, usePageCommands } from '@/components/page-activity.ts';
import { SEARCH_DELAY_MILLISECONDS } from '@/components/SearchInput.tsx';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useStoredList } from '@/components/useStoredList.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { EVERY_FILE, type FileScope, filterOf } from '@/lib/file-scope.ts';
import { folderOf } from '@/lib/format.ts';
import { hasShapeOf, isOneOf, isString } from '@/lib/stored-value.ts';
import { FilePreview } from './FilePreview.tsx';
import { type FavoriteFile, favoriteAsFound, isFavoriteFile, matchingFavorites, toggleFavorite } from './favorites.ts';
import { goToFile } from './go-to-file.ts';
import { ResultList } from './ResultList.tsx';
import {
  clearUnpinned,
  ghostSuggestion,
  isRecentSearch,
  matchingSearches,
  type RecentSearch,
  rememberSearch,
  togglePin,
} from './recent.ts';
import { filesPerRoot, resultRows } from './result-rows.ts';
import { SearchBar } from './SearchBar.tsx';
import { SearchFolders } from './SearchFolders.tsx';
import { SearchStart } from './SearchStart.tsx';
import { SearchSuggestions } from './SearchSuggestions.tsx';
import { SplitHandle } from './SplitHandle.tsx';
import { searchCommands } from './search-commands.ts';
import { storedSplit } from './split.ts';
import { useSearchRoots } from './useSearchRoots.ts';

const SPLIT_KEY = 'toolbox.search.split';

const NO_OPTIONS: ContentOptions = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

const SELECTION_MOVES: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };

const clamp = (value: number, count: number): number => Math.max(0, Math.min(value, count - 1));

/**
 * A favorite picked to view stands in for the search: alone in the list, from its own folder.
 */
function shownSearch(search: SearchState, viewed: FavoriteFile | undefined): SearchState {
  if (viewed === undefined) return search;

  return { files: [favoriteAsFound(viewed)], summary: undefined, error: undefined, isSearching: false };
}

const isShowingResults = (searchText: string, viewed: FavoriteFile | undefined): boolean =>
  searchText.trim() !== '' || viewed !== undefined;

const shownRoots = (searched: string[], viewed: FavoriteFile | undefined): string[] =>
  viewed === undefined ? searched : [folderOf(viewed.path)];

export default function SearchPage() {
  const [text, setText] = useStoredValue('toolbox.search.text', '', isString);
  const [mode, setMode] = useStoredValue<SearchMode>('toolbox.search.mode', 'content', isOneOf(SEARCH_MODES));
  const [options, setOptions] = useStoredValue('toolbox.search.options', NO_OPTIONS, hasShapeOf(NO_OPTIONS));
  const [scope, setScope] = useStoredValue<FileScope>('toolbox.search.scope', EVERY_FILE, hasShapeOf(EVERY_FILE));
  const [viewed, setViewed] = useState<FavoriteFile>();
  const [split, setSplit] = useState(() => storedSplit(readStored(SPLIT_KEY)));
  const [selected, setSelected] = useState(0);
  const [isSuggestionsOpen, setIsSuggestionsOpen] = useState(false);
  const [pickedText, setPickedText] = useState<string>();
  const [highlighted, setHighlighted] = useState<number | undefined>();
  const [existing, setExisting] = useState<ReadonlySet<string>>();
  const inputRef = useRef<HTMLInputElement>(null);
  const isActive = useIsPageActive();
  const gridRef = useRef<HTMLDivElement>(null);
  const { roots, searched, toggle, remove, add } = useSearchRoots();
  const recentSearches = useStoredList('toolbox.search.recentSearches', isRecentSearch);
  const favorites = useStoredList('toolbox.search.favoriteFiles', isFavoriteFile);
  /**
   * Not a SearchInput: the recent-search ghost and suggestions follow every key, only the search waits.
   */
  const settledText = useDebouncedValue(text, SEARCH_DELAY_MILLISECONDS);
  const searchText = text === pickedText ? text : settledText;
  const search = useSearch({ text: searchText, mode, roots: searched, filter: filterOf(scope), options });
  const shown = shownSearch(search, viewed);
  const rows = resultRows(shown.files);
  const row = rows[clamp(selected, rows.length)];
  const file = row === undefined ? undefined : shown.files[row.fileIndex];
  const line = row?.hitIndex === undefined ? file?.hits[0]?.line : file?.hits[row.hitIndex]?.line;
  const suggestions = matchingSearches(recentSearches.list, text);
  const favoritePaths = favorites.list.map((favorite) => favorite.path);
  const favoritesKey = favoritePaths.join('\n');
  const isFavorite = file !== undefined && favoritePaths.includes(file.path);
  const suggestionCount = matchingFavorites(favorites.list, text).length + suggestions.length;
  const isSuggesting = isSuggestionsOpen && suggestionCount > 0;
  const hasResults = isShowingResults(searchText, viewed);
  const ghostSearch = isSuggesting ? undefined : ghostSuggestion(recentSearches.list, text);

  const shownFavorites = matchingFavorites(favorites.list, text).map((favorite) => ({
    ...favorite,
    isMissing: existing !== undefined && !existing.has(favorite.path),
  }));

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!isActive) return;

    function focusSearch(event: globalThis.KeyboardEvent) {
      if (!(event.ctrlKey && event.key.toLowerCase() === 'l')) return;

      event.preventDefault();
      inputRef.current?.select();
    }

    window.addEventListener('keydown', focusSearch);

    return () => window.removeEventListener('keydown', focusSearch);
  }, [isActive]);

  function changeText(next: string) {
    setText(next);
    setViewed(undefined);
    setSelected(0);
    setHighlighted(undefined);
  }

  usePageCommands(searchCommands(mode, { onFocus: () => inputRef.current?.select(), onModeChange: changeMode }));

  function changeMode(next: SearchMode) {
    setMode(next);
    setViewed(undefined);
    setSelected(0);
    inputRef.current?.focus();
  }

  function changeOptions(next: ContentOptions) {
    setOptions(next);
    setViewed(undefined);
    setSelected(0);
  }

  function changeScope(next: FileScope) {
    setScope(next);
    setViewed(undefined);
    setSelected(0);
  }

  function closeSuggestions() {
    setIsSuggestionsOpen(false);
    setHighlighted(undefined);
  }

  function viewFavorite(favorite: FavoriteFile) {
    closeSuggestions();
    setViewed(favorite);
    setSelected(0);
    inputRef.current?.focus();
  }

  function openFavorite(favorite: FavoriteFile) {
    closeSuggestions();
    goToFile(favorite.path, undefined);
  }

  function flipFavorite(found: FoundFile) {
    favorites.update((current) => toggleFavorite(current, found));
  }

  function pickSuggestion(recent: RecentSearch) {
    setText(recent.text);
    setPickedText(recent.text);
    setMode(recent.mode);
    setViewed(undefined);
    setSelected(0);
    closeSuggestions();
  }

  function openHistory() {
    setIsSuggestionsOpen(true);
    setHighlighted(0);
    inputRef.current?.focus();
  }

  function changeSplit(ratio: number) {
    setSplit(ratio);
    writeStored(SPLIT_KEY, String(ratio));
  }

  function openSelected() {
    if (file !== undefined) goToFile(file.path, line);
  }

  function openRow(index: number) {
    const opened = rows[index];
    const openedFile = opened === undefined ? undefined : shown.files[opened.fileIndex];
    const hit = opened?.hitIndex === undefined ? openedFile?.hits[0] : openedFile?.hits[opened.hitIndex];

    setSelected(index);
    if (openedFile !== undefined) goToFile(openedFile.path, hit?.line);
  }

  function pickHighlighted(pickFile: (favorite: FavoriteFile) => void): boolean {
    if (highlighted === undefined) return false;

    const favorite = shownFavorites[highlighted];
    const recent = suggestions[highlighted - shownFavorites.length];

    if (favorite !== undefined) {
      pickFile(favorite);
      return true;
    }

    if (recent === undefined) return false;
    pickSuggestion(recent);
    return true;
  }

  function pickWithEnter(event: KeyboardEvent) {
    const pickFile = event.ctrlKey ? openFavorite : viewFavorite;

    if (pickHighlighted(pickFile)) event.preventDefault();
  }

  function moveThroughSuggestions(event: KeyboardEvent, move: number | undefined) {
    if (event.key === 'Escape') {
      closeSuggestions();
      return;
    }

    if (event.key === 'Enter') {
      pickWithEnter(event);
      return;
    }

    if (move === undefined) return;

    event.preventDefault();
    setHighlighted((current) => clamp(current === undefined ? 0 : current + move, suggestionCount));
  }

  function moveThroughResults(event: KeyboardEvent, move: number | undefined) {
    if (event.key === 'Enter') {
      event.preventDefault();
      openSelected();
      return;
    }

    if (move === undefined || rows.length === 0) return;

    event.preventDefault();
    setSelected((current) => clamp(clamp(current, rows.length) + move, rows.length));
  }

  function acceptsGhost(event: KeyboardEvent<HTMLInputElement>): boolean {
    const isAtEnd = event.currentTarget.selectionStart === text.length;

    return (event.key === 'Tab' && !event.shiftKey) || (event.key === 'ArrowRight' && isAtEnd);
  }

  function takeShortcut(event: KeyboardEvent<HTMLInputElement>): boolean {
    if (ghostSearch !== undefined && acceptsGhost(event)) {
      pickSuggestion(ghostSearch);
      return true;
    }

    if (isSuggesting || event.key !== 'ArrowDown' || text !== '') return false;
    openHistory();
    return true;
  }

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    const move = SELECTION_MOVES[event.key];

    if (takeShortcut(event)) {
      event.preventDefault();
      return;
    }

    const isInSuggestions = isSuggesting && (highlighted !== undefined || move !== undefined || event.key === 'Escape');

    if (isInSuggestions) moveThroughSuggestions(event, move);
    else moveThroughResults(event, move);
  }

  const rememberFinishedSearch = useEffectEvent(() => {
    const finished = searchText.trim();
    if (finished === '' || search.files.length === 0) return;

    recentSearches.update((current) => rememberSearch(current, { text: finished, mode }));
  });

  useEffect(() => {
    if (search.summary !== undefined) rememberFinishedSearch();
  }, [search.summary]);

  useEffect(() => {
    let isCurrent = true;
    if (!isSuggestionsOpen || favoritesKey === '') return;

    existingPaths(favoritesKey.split('\n'))
      .then((paths) => {
        if (isCurrent) setExisting(new Set(paths));
      })
      .catch(() => {
        if (isCurrent) setExisting(undefined);
      });

    return () => {
      isCurrent = false;
    };
  }, [isSuggestionsOpen, favoritesKey]);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <SearchBar
        inputRef={inputRef}
        text={text}
        mode={mode}
        options={options}
        scope={scope}
        onTextChange={changeText}
        onModeChange={changeMode}
        onOptionsChange={changeOptions}
        onScopeChange={changeScope}
        onKeyDown={handleKey}
        ghost={ghostSearch?.text.slice(text.length)}
        onInputBlur={closeSuggestions}
        folders={
          <SearchFolders
            roots={roots}
            onToggle={toggle}
            onRemove={remove}
            onAdd={add}
            filesPerRoot={
              hasResults
                ? filesPerRoot(
                    shown.files,
                    roots.map((root) => root.path),
                  )
                : undefined
            }
          />
        }
        suggestions={
          <SearchSuggestions
            isOpen={isSuggesting}
            favorites={shownFavorites}
            searches={suggestions}
            highlighted={highlighted}
            onPickFile={viewFavorite}
            onOpenFile={openFavorite}
            onPickSearch={pickSuggestion}
            onRemoveFile={(favorite) => favorites.update((current) => toggleFavorite(current, favorite))}
            onRemoveSearch={(recent) => recentSearches.update((current) => current.filter((kept) => kept !== recent))}
            onTogglePin={(recent) => recentSearches.update((current) => togglePin(current, recent))}
            onClearSearches={() => recentSearches.update(clearUnpinned)}
          />
        }
      />
      <div
        ref={gridRef}
        style={{ '--split': `${split * 100}%` } as CSSProperties}
        className={cn(
          'grid min-h-0 flex-1 grid-cols-1 gap-4',
          rows.length > 0 && 'lg:grid-cols-[minmax(0,var(--split))_1rem_minmax(0,1fr)] lg:gap-x-0',
        )}
      >
        {hasResults ? (
          <ResultList
            search={shown}
            rows={rows}
            selected={clamp(selected, rows.length)}
            roots={shownRoots(searched, viewed)}
            onSelect={setSelected}
            onOpen={openRow}
          />
        ) : (
          <SearchStart
            favorites={favorites.list}
            searches={recentSearches.list}
            onPickFile={viewFavorite}
            onOpenFile={openFavorite}
            onPickSearch={pickSuggestion}
          />
        )}
        {rows.length > 0 && (
          <>
            <SplitHandle containerRef={gridRef} ratio={split} onChange={changeSplit} />
            <FilePreview file={file} line={line} isFavorite={isFavorite} onToggleFavorite={flipFavorite} />
          </>
        )}
      </div>
    </div>
  );
}
