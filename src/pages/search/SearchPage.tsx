import { cn } from 'cn';
import { type CSSProperties, type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from 'react';
import { type ContentOptions, existingPaths, type FoundFile, type SearchMode } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useStoredList } from '@/components/useStoredList.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { FilePreview } from './FilePreview.tsx';
import { type FavoriteFile, isFavoriteFile, matchingFavorites, toggleFavorite } from './favorites.ts';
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
import { resultRows } from './result-rows.ts';
import { SearchBar } from './SearchBar.tsx';
import { SearchStart } from './SearchStart.tsx';
import { SearchSuggestions } from './SearchSuggestions.tsx';
import { SplitHandle } from './SplitHandle.tsx';
import { storedSplit } from './split.ts';
import { useSearchRoots } from './useSearchRoots.ts';

const TYPING_PAUSE_MILLISECONDS = 500;

const SPLIT_KEY = 'toolbox.search.split';

const NO_OPTIONS: ContentOptions = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

const SELECTION_MOVES: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };

const clamp = (value: number, count: number): number => Math.max(0, Math.min(value, count - 1));

export default function SearchPage() {
  const [text, setText] = useState('');
  const [mode, setMode] = useState<SearchMode>('content');
  const [options, setOptions] = useState(NO_OPTIONS);
  const [filter, setFilter] = useState('');
  const [split, setSplit] = useState(() => storedSplit(readStored(SPLIT_KEY)));
  const [selected, setSelected] = useState(0);
  const [isSuggestionsOpen, setIsSuggestionsOpen] = useState(false);
  const [pickedText, setPickedText] = useState<string>();
  const [highlighted, setHighlighted] = useState<number | undefined>();
  const [existing, setExisting] = useState<ReadonlySet<string>>();
  const inputRef = useRef<HTMLInputElement>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const { roots, searched, toggle, remove, add } = useSearchRoots();
  const recentSearches = useStoredList('toolbox.search.recentSearches', isRecentSearch);
  const favorites = useStoredList('toolbox.search.favoriteFiles', isFavoriteFile);
  const settledText = useDebouncedValue(text, TYPING_PAUSE_MILLISECONDS);
  const searchText = text === pickedText ? text : settledText;
  const settledFilter = useDebouncedValue(filter, TYPING_PAUSE_MILLISECONDS);
  const search = useSearch({ text: searchText, mode, roots: searched, filter: settledFilter, options });
  const rows = resultRows(search.files);
  const row = rows[clamp(selected, rows.length)];
  const file = row === undefined ? undefined : search.files[row.fileIndex];
  const line = row?.hitIndex === undefined ? file?.hits[0]?.line : file?.hits[row.hitIndex]?.line;
  const suggestions = matchingSearches(recentSearches.list, text);
  const favoritePaths = favorites.list.map((favorite) => favorite.path);
  const favoritesKey = favoritePaths.join('\n');
  const isFavorite = file !== undefined && favoritePaths.includes(file.path);
  const suggestionCount = matchingFavorites(favorites.list, text).length + suggestions.length;
  const isSuggesting = isSuggestionsOpen && suggestionCount > 0;
  const hasQuery = searchText.trim() !== '';
  const ghostSearch = isSuggesting ? undefined : ghostSuggestion(recentSearches.list, text);

  const shownFavorites = matchingFavorites(favorites.list, text).map((favorite) => ({
    ...favorite,
    isMissing: existing !== undefined && !existing.has(favorite.path),
  }));

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    function focusSearch(event: globalThis.KeyboardEvent) {
      if (!(event.ctrlKey && event.key.toLowerCase() === 'k')) return;

      event.preventDefault();
      inputRef.current?.select();
    }

    window.addEventListener('keydown', focusSearch);

    return () => window.removeEventListener('keydown', focusSearch);
  }, []);

  function changeText(next: string) {
    setText(next);
    setSelected(0);
    setHighlighted(undefined);
  }

  function changeMode(next: SearchMode) {
    setMode(next);
    setSelected(0);
    inputRef.current?.focus();
  }

  function changeOptions(next: ContentOptions) {
    setOptions(next);
    setSelected(0);
  }

  function changeFilter(next: string) {
    setFilter(next);
    setSelected(0);
  }

  function closeSuggestions() {
    setIsSuggestionsOpen(false);
    setHighlighted(undefined);
  }

  function pickFavorite(favorite: FavoriteFile) {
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
    setSelected(0);
    closeSuggestions();
  }

  function openHistory() {
    setIsSuggestionsOpen(true);
    setHighlighted(0);
    inputRef.current?.focus();
  }

  function toggleHistory() {
    if (isSuggestionsOpen) closeSuggestions();
    else openHistory();
  }

  function changeSplit(ratio: number) {
    setSplit(ratio);
    writeStored(SPLIT_KEY, String(ratio));
  }

  function openSelected() {
    if (file !== undefined) goToFile(file.path, line);
  }

  function pickHighlighted(): boolean {
    if (highlighted === undefined) return false;

    const favorite = shownFavorites[highlighted];
    const recent = suggestions[highlighted - shownFavorites.length];

    if (favorite !== undefined) {
      pickFavorite(favorite);
      return true;
    }

    if (recent === undefined) return false;
    pickSuggestion(recent);
    return true;
  }

  function moveThroughSuggestions(event: KeyboardEvent, move: number | undefined) {
    if (event.key === 'Escape') {
      closeSuggestions();
      return;
    }

    if (event.key === 'Enter') {
      if (pickHighlighted()) event.preventDefault();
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
        filter={filter}
        roots={roots}
        onTextChange={changeText}
        onModeChange={changeMode}
        onOptionsChange={changeOptions}
        onFilterChange={changeFilter}
        onRootToggle={toggle}
        onRootRemove={remove}
        onRootAdd={add}
        onKeyDown={handleKey}
        ghost={ghostSearch?.text.slice(text.length)}
        isHistoryOpen={isSuggesting}
        onHistoryToggle={toggleHistory}
        onInputBlur={closeSuggestions}
        suggestions={
          <SearchSuggestions
            isOpen={isSuggesting}
            favorites={shownFavorites}
            searches={suggestions}
            highlighted={highlighted}
            onPickFile={pickFavorite}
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
        {hasQuery ? (
          <ResultList
            search={search}
            rows={rows}
            selected={clamp(selected, rows.length)}
            onSelect={setSelected}
            onOpen={openSelected}
          />
        ) : (
          <SearchStart
            favorites={favorites.list}
            searches={recentSearches.list}
            onPickFile={pickFavorite}
            onPickSearch={pickSuggestion}
            onShowAll={openHistory}
          />
        )}
        {rows.length > 0 && <SplitHandle containerRef={gridRef} ratio={split} onChange={changeSplit} />}
        {rows.length > 0 && (
          <FilePreview file={file} line={line} isFavorite={isFavorite} onToggleFavorite={flipFavorite} />
        )}
      </div>
    </div>
  );
}
