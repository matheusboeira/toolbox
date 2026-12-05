import { cn } from 'cn';
import { AppWindow, File, FileArchive, FileCode, FileImage, FileText, type LucideIcon, Star } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { type FoundFile, type Preview, readPreview } from '@/api/search.ts';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { Button } from '@/components/ui/button.tsx';
import type { MessageKey } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { folderOf, formatBytes, formatDate } from '@/lib/format.ts';
import { KIND_TONES } from './FileBadge.tsx';
import { FindBar } from './FindBar.tsx';
import { UNKNOWN_SIZE } from './favorites.ts';
import { extensionOf, type FileKind, fileKindOf } from './file-kind.ts';
import { GoToFileMenu } from './GoToFileMenu.tsx';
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
        className="grid place-items-center rounded-xl border bg-card p-10"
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
      <header className="flex h-10 shrink-0 items-center gap-2 border-b pr-1 pl-4">
        <div className="flex min-w-0 flex-1 items-baseline gap-2 whitespace-nowrap">
          <span className="shrink-0 font-medium text-sm">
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
                  <div key={number} className={cn('flex pr-4', number === find.activeLine && 'bg-selected')}>
                    <span className="w-14 shrink-0 select-none pr-3 text-right text-muted-foreground tabular-nums">
                      {number}
                    </span>
                    <span className="whitespace-pre" style={{ tabSize: TAB_SIZE }}>
                      <HighlightedText
                        text={text}
                        ranges={find.highlights.get(number) ?? []}
                        current={find.currentRangeOf(number)}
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
        <FileSheet file={file} error={current?.error} isLoading={preview === undefined} />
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

const KIND_ICONS: Readonly<Record<FileKind, LucideIcon>> = {
  app: AppWindow,
  document: FileText,
  code: FileCode,
  archive: FileArchive,
  media: FileImage,
  other: File,
};

/**
 * `other` is a plural category, so its label cannot be a key named after it.
 */
const KIND_LABELS: Readonly<Record<FileKind, MessageKey>> = {
  app: 'search.kinds.app',
  document: 'search.kinds.document',
  code: 'search.kinds.code',
  archive: 'search.kinds.archive',
  media: 'search.kinds.media',
  other: 'search.kinds.unknown',
};

type FileSheetProps = { file: FoundFile; error: string | undefined; isLoading: boolean };

/**
 * A file with no text to show gets its kind, size and dates instead, centred in the space the text would take.
 */
function FileSheet({ file, error, isLoading }: FileSheetProps) {
  const { t, errorText } = useTranslation();
  const kind = fileKindOf(file.name);
  const Icon = KIND_ICONS[kind];
  const extension = extensionOf(file.name);
  const size = file.size === UNKNOWN_SIZE ? undefined : formatBytes(file.size);
  const note =
    error !== undefined ? errorText(error) : t(isLoading ? 'search.preview.loading' : 'search.preview.noText');

  return (
    <div className="grid min-h-0 flex-1 place-items-center overflow-auto p-6">
      <div className="flex w-full max-w-lg flex-col items-center gap-4 text-sm">
        <span className={cn('relative grid size-24 place-items-center rounded-3xl', KIND_TONES[kind])}>
          <Icon aria-hidden strokeWidth={1.5} className="size-11" />
          {extension !== '' && (
            <span className="absolute -bottom-2 max-w-20 truncate rounded-md bg-card px-2 font-mono font-semibold text-xs uppercase ring-1 ring-current">
              {extension}
            </span>
          )}
        </span>
        <div className="mt-2 flex max-w-full flex-col items-center gap-0.5 text-center">
          <p className="break-all font-semibold text-lg">{file.name}</p>
          <p className="text-muted-foreground">
            {[t(KIND_LABELS[kind]), size].filter((part) => part !== undefined).join(' · ')}
          </p>
        </div>
        <dl className="grid w-full grid-cols-[max-content_minmax(0,1fr)] rounded-xl border [&>*:nth-last-child(-n+2)]:border-b-0 [&>*]:border-b [&>*]:px-4 [&>*]:py-2.5">
          <dt className="text-muted-foreground">{t('search.preview.folder')}</dt>
          <dd className="break-all">{folderOf(file.path)}</dd>
          <dt className="text-muted-foreground">{t('search.preview.size')}</dt>
          <dd className="tabular-nums">{size ?? '—'}</dd>
          <dt className="text-muted-foreground">{t('search.preview.modified')}</dt>
          <dd className="tabular-nums">{file.modifiedMs > 0 ? formatDate(file.modifiedMs) : '—'}</dd>
        </dl>
        <p className="text-muted-foreground text-xs">{note}</p>
      </div>
    </div>
  );
}
