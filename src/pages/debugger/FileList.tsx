import { cn } from 'cn';
import { ChevronRight } from 'lucide-react';
import { type MouseEvent, useEffect, useEffectEvent, useRef, useState } from 'react';
import { VList, type VListHandle } from 'virtua';
import { useStoredList } from '@/components/useStoredList.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type FileRow, fileRows, folderOfFile, isInternalSource, isListedFile } from './file-rows.ts';
import type { Source } from './scripts.ts';

export type FileListProps = {
  sources: ReadonlyMap<string, Source>;
  filter: string;
  shownUrl: string | undefined;
  revealKey: number;
  onPick: (url: string) => void;
  onPickPinned: (url: string) => void;
};

/**
 * The shown file is revealed when it changes, when the list opens and when asked to: its folder opens and the list
 * scrolls to it, once its row exists.
 */
export function FileList({ sources, filter, shownUrl, revealKey, onPick, onPickPinned }: FileListProps) {
  const { t } = useTranslation();
  const [isInternalShown, setIsInternalShown] = useState(false);
  const { list: collapsedList, update: updateCollapsed } = useStoredList('toolbox.debugger.collapsedFolders', isText);
  const rows = fileRows(sources.keys(), { filter, isInternalShown, collapsedFolders: new Set(collapsedList) });
  const listRef = useRef<VListHandle>(null);
  const [revealing, setRevealing] = useState<string>();
  const revealingIndex = rows.findIndex((row) => row.type === 'file' && row.url === revealing);

  const reveal = useEffectEvent((url: string | undefined) => {
    if (!isListedFile(sources, url)) return;

    const folder = folderOfFile(url);
    updateCollapsed((current) => (current.includes(folder) ? current.filter((known) => known !== folder) : current));
    if (isInternalSource(url)) setIsInternalShown(true);
    setRevealing(url);
  });

  useEffect(() => {
    if (revealKey >= 0) reveal(shownUrl);
  }, [shownUrl, revealKey]);

  useEffect(() => {
    if (revealingIndex < 0) return;

    listRef.current?.scrollToIndex(revealingIndex, { align: 'nearest' });
    setRevealing(undefined);
  }, [revealingIndex]);

  function toggleFolder(path: string) {
    updateCollapsed((current) =>
      current.includes(path) ? current.filter((known) => known !== path) : [...current, path],
    );
  }

  if (rows.length === 0) {
    return <p className="p-2 text-muted-foreground text-xs">{t('debugger.sources.empty')}</p>;
  }

  return (
    <VList ref={listRef} className="min-h-0 flex-1">
      {rows.map((row) => (
        <FileListRow
          key={rowKey(row)}
          row={row}
          shownUrl={shownUrl}
          isInternalShown={isInternalShown}
          onPick={(url, event) => (event.ctrlKey || event.metaKey ? onPickPinned : onPick)(url)}
          onToggleInternal={() => setIsInternalShown(!isInternalShown)}
          onToggleFolder={toggleFolder}
        />
      ))}
    </VList>
  );
}

type FileListRowProps = {
  row: FileRow;
  shownUrl: string | undefined;
  isInternalShown: boolean;
  onPick: (url: string, event: MouseEvent) => void;
  onToggleInternal: () => void;
  onToggleFolder: (path: string) => void;
};

function FileListRow({ row, shownUrl, isInternalShown, onPick, onToggleInternal, onToggleFolder }: FileListRowProps) {
  const { t } = useTranslation();

  if (row.type === 'folder') {
    return (
      <button
        type="button"
        title={row.path}
        aria-expanded={row.isOpen}
        onClick={() => onToggleFolder(row.path)}
        className="mt-1.5 flex w-full min-w-0 items-center gap-1 rounded-md px-1 py-0.5 text-left text-muted-foreground text-xs hover:bg-accent hover:text-foreground"
      >
        <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 transition-transform', row.isOpen && 'rotate-90')} />
        <span className="truncate">{row.path || '/'}</span>
        <span className="ml-auto shrink-0 pl-2 tabular-nums">{row.count}</span>
      </button>
    );
  }

  if (row.type === 'internal') {
    return (
      <button
        type="button"
        aria-expanded={isInternalShown}
        onClick={onToggleInternal}
        className="mt-2 flex w-full items-center gap-1 rounded-md px-2 py-1 text-left text-muted-foreground text-xs hover:bg-accent hover:text-foreground"
      >
        <ChevronRight aria-hidden className={cn('size-3.5 transition-transform', isInternalShown && 'rotate-90')} />
        {t('debugger.files.internal', { count: row.count })}
      </button>
    );
  }

  return (
    <button
      type="button"
      title={row.path}
      onClick={(event) => onPick(row.url, event)}
      className={cn(
        'flex w-full rounded-md px-2 py-1 pl-4 text-left text-xs hover:bg-accent',
        row.url === shownUrl && 'bg-selected',
      )}
    >
      <span className="truncate font-medium">{row.name}</span>
    </button>
  );
}

const isText = (value: unknown): value is string => typeof value === 'string';

function rowKey(row: FileRow): string {
  if (row.type === 'file') return row.url;
  if (row.type === 'folder') return `folder:${row.path}`;

  return 'internal';
}
