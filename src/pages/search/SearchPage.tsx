import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import type { ContentOptions, SearchMode } from '@/api/search.ts';
import { useSearch } from '@/api/useSearch.ts';
import { PageHeader } from '@/components/PageHeader.tsx';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { FilePreview } from './FilePreview.tsx';
import { goToFile } from './go-to-file.ts';
import { ResultList } from './ResultList.tsx';
import { resultRows } from './result-rows.ts';
import { SearchBar } from './SearchBar.tsx';
import { useSearchRoots } from './useSearchRoots.ts';

const TYPING_PAUSE_MILLISECONDS = 120;

const NO_OPTIONS: ContentOptions = { isCaseSensitive: false, isWholeWord: false, isRegex: false };

const SELECTION_MOVES: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };

export default function SearchPage() {
  const { t } = useTranslation();
  const [text, setText] = useState('');
  const [mode, setMode] = useState<SearchMode>('content');
  const [options, setOptions] = useState(NO_OPTIONS);
  const [selected, setSelected] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const { roots, searched, toggle, remove, add } = useSearchRoots();
  const settledText = useDebouncedValue(text, TYPING_PAUSE_MILLISECONDS);
  const search = useSearch({ text: settledText, mode, roots: searched, options });
  const rows = resultRows(search.files);
  const row = rows[Math.min(selected, rows.length - 1)];
  const file = row === undefined ? undefined : search.files[row.fileIndex];
  const line = row?.hitIndex === undefined ? file?.hits[0]?.line : file?.hits[row.hitIndex]?.line;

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

  function openSelected() {
    if (file !== undefined) goToFile(file.path, line);
  }

  function moveSelection(event: KeyboardEvent) {
    const move = SELECTION_MOVES[event.key];

    if (event.key === 'Enter') {
      event.preventDefault();
      openSelected();
      return;
    }

    if (move === undefined || rows.length === 0) return;

    event.preventDefault();
    setSelected((current) => Math.max(0, Math.min(Math.min(current, rows.length - 1) + move, rows.length - 1)));
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <PageHeader
        eyebrow={t('app.utility')}
        title={t('pages.search.title')}
        description={t('pages.search.description')}
      />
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
        onKeyDown={moveSelection}
      />
      <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)]">
        <ResultList
          search={search}
          rows={rows}
          selected={selected}
          hasQuery={settledText.trim() !== ''}
          onSelect={setSelected}
          onOpen={openSelected}
        />
        <FilePreview file={file} line={line} />
      </div>
    </div>
  );
}
