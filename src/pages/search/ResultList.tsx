import { cn } from 'cn';
import { Info } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { VList, type VListHandle } from 'virtua';
import type { FoundFile } from '@/api/search.ts';
import type { SearchState } from '@/api/useSearch.ts';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import type { MessageKey } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import { UNKNOWN_SIZE } from './favorites.ts';
import { OpenFileButton } from './OpenFileButton.tsx';
import { placeOf, type ResultRow } from './result-rows.ts';

export type ResultListProps = {
  search: SearchState;
  rows: ResultRow[];
  selected: number;
  roots: readonly string[];
  onSelect: (index: number) => void;
  onOpen: (index: number) => void;
};

export function ResultList({ search, rows, selected, roots, onSelect, onOpen }: ResultListProps) {
  const { t } = useTranslation();
  const listRef = useRef<VListHandle>(null);

  useEffect(() => {
    listRef.current?.scrollToIndex(selected, { align: 'nearest' });
  }, [selected]);

  return (
    <section
      aria-label={t('search.results.label')}
      className={cn(
        'relative flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card',
        rows.length === 0 && 'self-start',
      )}
    >
      {search.isSearching && (
        <div aria-hidden className="absolute inset-x-0 top-0 h-0.5 overflow-hidden bg-primary/20">
          <div className="h-full w-1/3 animate-progress bg-primary motion-reduce:w-full motion-reduce:animate-none" />
        </div>
      )}
      <header className="flex h-10 min-w-0 shrink-0 items-center gap-2 whitespace-nowrap border-b px-4 text-muted-foreground text-xs">
        <SummaryLine search={search} roots={roots} />
      </header>
      {rows.length === 0 ? (
        <p className="p-10 text-center text-muted-foreground text-sm">{t(emptyMessage(search))}</p>
      ) : (
        <VList ref={listRef} className="flex-1 p-1.5" aria-label={t('search.results.list')}>
          {rows.map((row, index) => (
            <ResultRowView
              key={`${row.fileIndex}:${row.hitIndex ?? 'file'}`}
              file={search.files[row.fileIndex]}
              row={row}
              roots={roots}
              isSelected={index === selected}
              onSelect={() => onSelect(index)}
              onOpen={() => onOpen(index)}
            />
          ))}
        </VList>
      )}
    </section>
  );
}

function SummaryLine({ search, roots }: { search: SearchState; roots: readonly string[] }) {
  const { t, errorText } = useTranslation();
  const { files, summary, isSearching, error } = search;
  const hits = files.reduce((total, file) => total + file.hits.length, 0);

  if (error !== undefined) return <span className="text-destructive">{errorText(error)}</span>;

  return (
    <>
      <span className="shrink-0 font-medium text-foreground tabular-nums">{files.length}</span>
      <span className="shrink-0">{t('search.results.files', { count: files.length })}</span>
      {hits > 0 && (
        <span className="min-w-0 truncate tabular-nums">{t('search.results.matches', { count: hits })}</span>
      )}
      <span className="min-w-0 truncate tabular-nums" title={roots.join('\n')}>
        {t('search.results.folders', { count: roots.length })}
      </span>
      {summary?.isTruncated && (
        <span className="flex min-w-0 items-center gap-1" title={t('search.results.truncatedHint')}>
          <Info aria-hidden className="size-3.5 shrink-0" />
          <span className="truncate">{t('search.results.truncated', { count: files.length })}</span>
        </span>
      )}
      <span className="ml-auto shrink-0 pl-2 font-mono tabular-nums">
        {isSearching
          ? t('search.results.searching')
          : summary && t('search.results.elapsed', { milliseconds: summary.elapsedMs })}
      </span>
    </>
  );
}

function emptyMessage(search: SearchState): MessageKey {
  if (search.isSearching) return 'search.results.empty.searching';

  return 'search.results.empty.nothingFound';
}

type ResultRowViewProps = {
  file: FoundFile | undefined;
  row: ResultRow;
  roots: readonly string[];
  isSelected: boolean;
  onSelect: () => void;
  onOpen: () => void;
};

function ResultRowView({ file, row, roots, isSelected, onSelect, onOpen }: ResultRowViewProps) {
  const { t } = useTranslation();

  if (file === undefined) return null;

  const hit = row.hitIndex === undefined ? undefined : file.hits[row.hitIndex];
  const className = cn(
    'flex w-full min-w-0 cursor-pointer items-center gap-3 rounded-md text-left hover:bg-accent',
    isSelected && 'bg-selected hover:bg-selected',
  );

  if (hit !== undefined) {
    return (
      <button
        type="button"
        aria-current={isSelected || undefined}
        tabIndex={-1}
        className={cn(className, 'py-0.5 pr-2 pl-12 font-mono text-xs')}
        onClick={onSelect}
        onDoubleClick={onOpen}
      >
        <span className="w-8 shrink-0 text-right text-muted-foreground tabular-nums">{hit.line}</span>
        <span className="truncate whitespace-pre">
          <HighlightedText text={hit.text.trimStart()} ranges={shiftRanges(hit.ranges, hit.text)} />
        </span>
      </button>
    );
  }

  return (
    <div className="group relative">
      <button
        type="button"
        aria-current={isSelected || undefined}
        tabIndex={-1}
        className={cn(className, 'px-2 py-1.5 pr-11')}
        onClick={onSelect}
        onDoubleClick={onOpen}
      >
        <FileBadge name={file.name} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate font-medium text-sm">{file.name}</span>
          <FolderLine path={file.path} roots={roots} />
        </span>
        {file.hits.length > 0 ? (
          <span className="shrink-0 rounded-full bg-muted px-2 py-0.5 font-mono text-muted-foreground text-xs tabular-nums">
            {file.hits.length}
          </span>
        ) : (
          <span className="shrink-0 text-muted-foreground text-xs tabular-nums">
            {file.size === UNKNOWN_SIZE ? '' : formatBytes(file.size)}
          </span>
        )}
      </button>
      <OpenFileButton label={t('search.results.open')} isShown={isSelected} onOpen={onOpen} />
    </div>
  );
}

function shiftRanges(ranges: [number, number][], text: string): [number, number][] {
  const indent = text.length - text.trimStart().length;

  return ranges.map(([start, end]) => [start - indent, end - indent]);
}

function FolderLine({ path, roots }: { path: string; roots: readonly string[] }) {
  const { rootName, folder } = placeOf(path, roots);

  return (
    <span className="flex min-w-0 items-center gap-1.5 text-muted-foreground text-xs" title={path}>
      {rootName !== undefined && <span className="shrink-0 rounded-sm bg-muted px-1.5 leading-4">{rootName}</span>}
      <span className="truncate">{folder}</span>
    </span>
  );
}
