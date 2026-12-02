import { cn } from 'cn';
import { type CSSProperties, type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from 'react';
import type { ContentOptions, SearchMode } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useStoredList } from '@/components/useStoredList.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { FilePreview } from './FilePreview.tsx';
import { goToFile } from './go-to-file.ts';
import { ResultList } from './ResultList.tsx';
import { isRecentSearch, matchingSearches, type RecentSearch, rememberSearch } from './recent.ts';
import { resultRows } from './result-rows.ts';
import { SearchBar } from './SearchBar.tsx';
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
  const [split, setSplit] = useState(() => storedSplit(readStored(SPLIT_KEY)));
  const [selected, setSelected] = useState(0);
  const [isSuggestionsOpen, setIsSuggestionsOpen] = useState(false);
  const [pickedText, setPickedText] = useState<string>();
  const [highlighted, setHighlighted] = useState<number | undefined>();
  const inputRef = useRef<HTMLInputElement>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const { roots, searched, toggle, remove, add } = useSearchRoots();
  const recentSearches = useStoredList('toolbox.search.recentSearches', isRecentSearch);
  const settledText = useDebouncedValue(text, TYPING_PAUSE_MILLISECONDS);
  const searchText = text === pickedText ? text : settledText;
  const search = useSearch({ text: searchText, mode, roots: searched, options });
  const rows = resultRows(search.files);
  const row = rows[clamp(selected, rows.length)];
  const file = row === undefined ? undefined : search.files[row.fileIndex];
  const line = row?.hitIndex === undefined ? file?.hits[0]?.line : file?.hits[row.hitIndex]?.line;
  const suggestions = matchingSearches(recentSearches.list, text);
  const isSuggesting = isSuggestionsOpen && suggestions.length > 0;

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    function focusSearch(event: globalThis.KeyboardEvent) {
      if (!(event.ctrlKey && event.key.toLowerCase() === 'k')) return;

      event.preventDefault();
      inputRef.current?.select();
      setIsSuggestionsOpen(true);
    }

    window.addEventListener('keydown', focusSearch);

    return () => window.removeEventListener('keydown', focusSearch);
  }, []);

  function changeText(next: string) {
    setText(next);
    setSelected(0);
    setHighlighted(undefined);
    setIsSuggestionsOpen(true);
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

  function closeSuggestions() {
    setIsSuggestionsOpen(false);
    setHighlighted(undefined);
  }

  function pickSuggestion(recent: RecentSearch) {
    setText(recent.text);
    setPickedText(recent.text);
    setMode(recent.mode);
    setSelected(0);
    closeSuggestions();
  }

  function changeSplit(ratio: number) {
    setSplit(ratio);
    writeStored(SPLIT_KEY, String(ratio));
  }

  function openSelected() {
    if (file !== undefined) goToFile(file.path, line);
  }

  function moveThroughSuggestions(event: KeyboardEvent, move: number | undefined) {
    const picked = highlighted === undefined ? undefined : suggestions[highlighted];

    if (event.key === 'Escape') {
      closeSuggestions();
      return;
    }

    if (event.key === 'Enter' && picked !== undefined) {
      event.preventDefault();
      pickSuggestion(picked);
      return;
    }

    if (move === undefined) return;

    event.preventDefault();
    setHighlighted((current) => clamp(current === undefined ? 0 : current + move, suggestions.length));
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

  function handleKey(event: KeyboardEvent) {
    const move = SELECTION_MOVES[event.key];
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

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <SearchBar
        inputRef={inputRef}
        text={text}
        mode={mode}
        options={options}
        roots={roots}
        onTextChange={changeText}
        onModeChange={changeMode}
        onOptionsChange={changeOptions}
        onRootToggle={toggle}
        onRootRemove={remove}
        onRootAdd={add}
        onKeyDown={handleKey}
        onInputClick={() => setIsSuggestionsOpen(true)}
        onInputBlur={closeSuggestions}
        suggestions={
          <SearchSuggestions
            isOpen={isSuggesting}
            suggestions={suggestions}
            highlighted={highlighted}
            onPick={pickSuggestion}
            onRemove={(recent) => recentSearches.update((current) => current.filter((kept) => kept !== recent))}
            onClear={() => recentSearches.update(() => [])}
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
        <ResultList
          search={search}
          rows={rows}
          selected={clamp(selected, rows.length)}
          hasQuery={searchText.trim() !== ''}
          onSelect={setSelected}
          onOpen={openSelected}
        />
        {rows.length > 0 && <SplitHandle containerRef={gridRef} ratio={split} onChange={changeSplit} />}
        {rows.length > 0 && <FilePreview file={file} line={line} />}
      </div>
    </div>
  );
}
