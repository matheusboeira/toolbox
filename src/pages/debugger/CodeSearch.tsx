import { cn } from 'cn';
import { ChevronRight, HardDrive } from 'lucide-react';
import { useState } from 'react';
import { VList } from 'virtua';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { pathOf } from './scripts.ts';
import { type HitRow, hitRows, type SourceHit, type SourceSearch } from './search-sources.ts';
import { hitKey, useHitColors } from './useHitColors.ts';

export type CodeSearchProps = {
  search: SourceSearch;
  onPick: (url: string, line: number) => void;
};

/**
 * Collapsed files stay collapsed until the query changes; new files loading in the meantime keep them so.
 */
export function CodeSearch({ search, onPick }: CodeSearchProps) {
  const { t } = useTranslation();
  const [collapsedUrls, setCollapsedUrls] = useState<ReadonlySet<string>>(new Set());
  const [collapsedQuery, setCollapsedQuery] = useState(search.query);
  const rows = hitRows(search.files, collapsedUrls);
  const colors = useHitColors(search.files);

  if (search.query !== collapsedQuery) {
    setCollapsedQuery(search.query);
    setCollapsedUrls(new Set());
  }

  function toggle(url: string) {
    const next = new Set(collapsedUrls);

    if (!next.delete(url)) next.add(url);
    setCollapsedUrls(next);
  }

  return (
    <>
      {search.isInvalidPattern ? (
        <p className="px-1 text-destructive text-xs">{t('errors.invalid-pattern')}</p>
      ) : (
        <p className="px-1 text-muted-foreground text-xs">
          {t('debugger.codeSearch.summary', { count: search.hitCount, files: search.files.length })}
          {search.isTruncated && ` ${t('debugger.codeSearch.truncated')}`}
        </p>
      )}
      <VList className="min-h-0 flex-1">
        {rows.map((row, index) =>
          row.type === 'file' ? (
            <FileHeader key={row.url} row={row} isFirst={index === 0} onToggle={toggle} onPick={onPick} />
          ) : (
            <HitLine
              key={`${row.url}:${row.hit.line}`}
              url={row.url}
              hit={row.hit}
              tokens={colors?.get(hitKey(row.url, row.hit.line))}
              onPick={onPick}
            />
          ),
        )}
      </VList>
    </>
  );
}

type FileHeaderProps = {
  row: Extract<HitRow, { type: 'file' }>;
  isFirst: boolean;
  onToggle: (url: string) => void;
  onPick: (url: string, line: number) => void;
};

function FileHeader({ row, isFirst, onToggle, onPick }: FileHeaderProps) {
  const { t } = useTranslation();
  const path = pathOf(row.url).replace(/^\//, '');
  const cut = path.lastIndexOf('/') + 1;
  const toggleLabel = t(row.isOpen ? 'debugger.codeSearch.collapse' : 'debugger.codeSearch.expand');

  return (
    <div className={cn(!isFirst && 'pt-2')}>
      <div className={cn('flex min-w-0 items-center gap-1 pb-1', !isFirst && 'border-t pt-2')}>
        {row.count > 0 ? (
          <button
            type="button"
            aria-expanded={row.isOpen}
            aria-label={toggleLabel}
            title={toggleLabel}
            onClick={() => onToggle(row.url)}
            className="grid size-5 shrink-0 place-items-center rounded-sm text-muted-foreground hover:bg-accent hover:text-foreground"
          >
            <ChevronRight aria-hidden className={cn('size-3.5 transition-transform', row.isOpen && 'rotate-90')} />
          </button>
        ) : (
          <span aria-hidden className="size-5 shrink-0" />
        )}
        <button
          type="button"
          title={path}
          onClick={() => onPick(row.url, row.firstLine)}
          className="flex min-w-0 flex-1 items-baseline gap-1.5 rounded-sm text-left text-xs hover:underline"
        >
          <span className="shrink-0 font-semibold">{path.slice(cut)}</span>
          <span className="truncate text-muted-foreground">{path.slice(0, cut)}</span>
        </button>
        {row.isOnDisk && (
          <HardDrive
            role="img"
            aria-label={t('debugger.codeSearch.onDisk')}
            className="size-3.5 shrink-0 text-muted-foreground"
          >
            <title>{t('debugger.codeSearch.onDisk')}</title>
          </HardDrive>
        )}
        {row.count > 0 && (
          <span className="shrink-0 rounded-full bg-muted px-1.5 text-muted-foreground text-xs tabular-nums">
            {row.count}
          </span>
        )}
      </div>
    </div>
  );
}

type HitLineProps = {
  url: string;
  hit: SourceHit;
  tokens: SyntaxToken[] | undefined;
  onPick: (url: string, line: number) => void;
};

function HitLine({ url, hit, tokens, onPick }: HitLineProps) {
  return (
    <button
      type="button"
      title={hit.text}
      onClick={() => onPick(url, hit.line)}
      className="flex w-full min-w-0 gap-2 rounded-md py-0.5 pr-1 pl-4 text-left font-mono text-xs hover:bg-accent"
    >
      <span className="w-8 shrink-0 text-right text-muted-foreground tabular-nums">{hit.line + 1}</span>
      <span className="truncate whitespace-pre">
        <HighlightedText text={hit.text} ranges={hit.ranges} tokens={tokens} />
      </span>
    </button>
  );
}
