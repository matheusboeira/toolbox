import { cn } from 'cn';
import { Star } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { type FoundFile, type Preview, readPreview } from '@/api/search.ts';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { folderOf, formatBytes, formatDate } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import { FindBar } from './FindBar.tsx';
import { GoToFileMenu } from './GoToFileMenu.tsx';
import { HighlightedText } from './HighlightedText.tsx';
import { useFileFind } from './useFileFind.ts';
import { useSyntaxColors } from './useSyntaxColors.ts';

export type FilePreviewProps = {
  file: FoundFile | undefined;
  line: number | undefined;
  isFavorite: boolean;
  onToggleFavorite: (file: FoundFile) => void;
};

/**
 * The line numbers' `w-14` plus the row's `pr-4`, beside the widest line.
 */
const LINE_GUTTER = '4.5rem';

type Loaded = { path: string; preview: Preview | undefined; error: string | undefined };

export function FilePreview({ file, line, isFavorite, onToggleFavorite }: FilePreviewProps) {
  const { t } = useTranslation();
  const [loaded, setLoaded] = useState<Loaded | undefined>();
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const path = file?.path;
  const current = loaded?.path === path ? loaded : undefined;
  const preview = current?.preview;
  const lines = preview?.type === 'text' ? preview.lines : undefined;
  const lineCount = lines?.length ?? 0;
  const syntaxLines = useSyntaxColors(path, lines);
  const find = useFileFind(lines, file?.hits ?? [], line);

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
    if (find.activeLine !== undefined && lineCount >= find.activeLine) {
      listRef.current?.scrollToIndex(find.activeLine - 1, { align: 'center' });
    }
  }, [find.activeLine, lineCount]);

  if (file === undefined) {
    return (
      <section
        aria-label={t('search.preview.label')}
        className="grid place-items-center rounded-xl border border-dashed p-10"
      >
        <p className="text-muted-foreground text-sm">{t('search.preview.pick')}</p>
      </section>
    );
  }

  return (
    <section
      aria-label={t('search.preview.label')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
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
        <FavoriteButton isFavorite={isFavorite} onToggle={() => onToggleFavorite(file)} />
        <GoToFileMenu path={file.path} line={line} />
      </header>
      {preview?.type === 'text' ? (
        <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto py-2 font-mono text-xs leading-relaxed">
          <div style={{ width: `calc(${widestLine(preview.lines)}ch + ${LINE_GUTTER})`, minWidth: '100%' }}>
            <Virtualizer ref={listRef} scrollRef={scrollRef}>
              {preview.lines.map((text, index) => {
                const number = index + 1;

                return (
                  <div
                    key={number}
                    className={cn(
                      'flex pr-4',
                      number === find.activeLine && 'bg-primary/10 shadow-[inset_2px_0_0_var(--primary)]',
                    )}
                  >
                    <span className="w-14 shrink-0 select-none pr-3 text-right text-muted-foreground tabular-nums">
                      {number}
                    </span>
                    <span className="whitespace-pre" style={{ tabSize: TAB_SIZE }}>
                      <HighlightedText
                        text={text}
                        ranges={find.highlights.get(number) ?? []}
                        tokens={syntaxLines?.[index]}
                      />
                    </span>
                  </div>
                );
              })}
            </Virtualizer>
          </div>
        </div>
      ) : (
        <FileFacts file={file} error={current?.error} isLoading={preview === undefined} />
      )}
      {find.isOpen && lines !== undefined && (
        <FindBar
          focusKey={find.openings}
          query={find.query}
          total={find.matches.length}
          current={find.current}
          onQueryChange={find.changeQuery}
          onNext={find.next}
          onPrevious={find.previous}
          onClose={find.close}
        />
      )}
      {preview?.type === 'text' && preview.isTruncated && (
        <p className="border-t px-4 py-2 text-muted-foreground text-xs">{t('search.preview.truncated')}</p>
      )}
    </section>
  );
}

type FavoriteButtonProps = { isFavorite: boolean; onToggle: () => void };

function FavoriteButton({ isFavorite, onToggle }: FavoriteButtonProps) {
  const { t } = useTranslation();
  const label = t(isFavorite ? 'search.favorites.remove' : 'search.favorites.add');

  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-sm"
      aria-pressed={isFavorite}
      aria-label={label}
      title={label}
      className={cn('shrink-0', isFavorite && 'text-primary-ink')}
      onClick={onToggle}
    >
      <Star aria-hidden className={cn(isFavorite && 'fill-current')} />
    </Button>
  );
}

type FileFactsProps = { file: FoundFile; error: string | undefined; isLoading: boolean };

function FileFacts({ file, error, isLoading }: FileFactsProps) {
  const { t, errorText } = useTranslation();
  const note =
    error !== undefined ? errorText(error) : t(isLoading ? 'search.preview.loading' : 'search.preview.noText');

  return (
    <div className="flex flex-col gap-4 p-5 text-sm">
      <dl className="grid grid-cols-[max-content_minmax(0,1fr)] gap-x-4 gap-y-2">
        <dt className="text-muted-foreground">{t('search.preview.folder')}</dt>
        <dd className="break-all">{folderOf(file.path)}</dd>
        <dt className="text-muted-foreground">{t('search.preview.size')}</dt>
        <dd className="tabular-nums">{formatBytes(file.size)}</dd>
        <dt className="text-muted-foreground">{t('search.preview.modified')}</dt>
        <dd className="tabular-nums">{file.modifiedMs > 0 ? formatDate(file.modifiedMs) : '—'}</dd>
      </dl>
      <p className="text-muted-foreground text-xs">{note}</p>
    </div>
  );
}
