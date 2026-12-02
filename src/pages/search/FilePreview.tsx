import { cn } from 'cn';
import { useEffect, useRef, useState } from 'react';
import { VList, type VListHandle } from 'virtua';
import { type FoundFile, type Preview, readPreview } from '@/api/search.ts';
import { folderOf, formatBytes, formatDate } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import { GoToFileMenu } from './GoToFileMenu.tsx';
import { HighlightedText } from './HighlightedText.tsx';

export type FilePreviewProps = {
  file: FoundFile | undefined;
  line: number | undefined;
};

type Loaded = { path: string; preview: Preview | undefined; error: string | undefined };

export function FilePreview({ file, line }: FilePreviewProps) {
  const [loaded, setLoaded] = useState<Loaded | undefined>();
  const listRef = useRef<VListHandle>(null);
  const path = file?.path;
  const current = loaded?.path === path ? loaded : undefined;
  const preview = current?.preview;
  const lineCount = preview?.type === 'text' ? preview.lines.length : 0;
  const rangesByLine = new Map(file?.hits.map((hit) => [hit.line, hit.ranges]));

  useEffect(() => {
    let isCurrent = true;
    if (path === undefined) return;

    readPreview(path)
      .then((read) => {
        if (isCurrent) setLoaded({ path, preview: read, error: undefined });
      })
      .catch((error: unknown) => {
        if (isCurrent) setLoaded({ path, preview: undefined, error: String(error) });
      });

    return () => {
      isCurrent = false;
    };
  }, [path]);

  useEffect(() => {
    if (line !== undefined && lineCount >= line) listRef.current?.scrollToIndex(line - 1, { align: 'center' });
  }, [line, lineCount]);

  if (file === undefined) {
    return (
      <section aria-label="Preview" className="grid place-items-center rounded-xl border border-dashed p-10">
        <p className="text-muted-foreground text-sm">Pick a result to preview it here.</p>
      </section>
    );
  }

  return (
    <section aria-label="Preview" className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card">
      <header className="flex items-center gap-3 border-b px-4 py-2.5">
        <FileBadge name={file.name} />
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate font-medium text-sm">
            {file.name}
            {line !== undefined && <span className="font-mono text-muted-foreground">:{line}</span>}
          </span>
          <span className="truncate text-muted-foreground text-xs" title={file.path}>
            {folderOf(file.path)}
          </span>
        </div>
        <GoToFileMenu path={file.path} line={line} />
      </header>
      {preview?.type === 'text' ? (
        <VList ref={listRef} className="flex-1 py-2 font-mono text-xs leading-relaxed">
          {preview.lines.map((text, index) => {
            const number = index + 1;

            return (
              <div
                key={number}
                className={cn('flex pr-4', number === line && 'bg-primary/10 shadow-[inset_2px_0_0_var(--primary)]')}
              >
                <span className="w-14 shrink-0 select-none pr-3 text-right text-muted-foreground tabular-nums">
                  {number}
                </span>
                <span className="whitespace-pre">
                  <HighlightedText text={text} ranges={rangesByLine.get(number) ?? []} />
                </span>
              </div>
            );
          })}
        </VList>
      ) : (
        <FileFacts file={file} note={current?.error ?? (preview ? 'No text preview for this file.' : 'Loading…')} />
      )}
      {preview?.type === 'text' && preview.isTruncated && (
        <p className="border-t px-4 py-2 text-muted-foreground text-xs">
          Showing the first 512 KB. Go to file for the rest.
        </p>
      )}
    </section>
  );
}

type FileFactsProps = { file: FoundFile; note: string };

function FileFacts({ file, note }: FileFactsProps) {
  return (
    <div className="flex flex-col gap-4 p-5 text-sm">
      <dl className="grid grid-cols-[max-content_minmax(0,1fr)] gap-x-4 gap-y-2">
        <dt className="text-muted-foreground">Folder</dt>
        <dd className="break-all">{folderOf(file.path)}</dd>
        <dt className="text-muted-foreground">Size</dt>
        <dd className="tabular-nums">{formatBytes(file.size)}</dd>
        <dt className="text-muted-foreground">Modified</dt>
        <dd className="tabular-nums">{file.modifiedMs > 0 ? formatDate(file.modifiedMs) : '—'}</dd>
      </dl>
      <p className="text-muted-foreground text-xs">{note}</p>
    </div>
  );
}
