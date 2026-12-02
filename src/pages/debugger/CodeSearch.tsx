import { VList } from 'virtua';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { pathOf } from './scripts.ts';
import { hitRows, type SourceSearch } from './search-sources.ts';
import { hitKey, useHitColors } from './useHitColors.ts';

export type CodeSearchProps = {
  search: SourceSearch;
  onPick: (url: string, line: number) => void;
};

export function CodeSearch({ search, onPick }: CodeSearchProps) {
  const { t } = useTranslation();
  const rows = hitRows(search.files);
  const colors = useHitColors(search.files);

  return (
    <>
      <p className="px-1 text-muted-foreground text-xs">
        {t('debugger.codeSearch.summary', { count: search.hitCount, files: search.files.length })}
        {search.isTruncated && ` ${t('debugger.codeSearch.truncated')}`}
      </p>
      <VList className="min-h-0 flex-1">
        {rows.map((row) =>
          row.type === 'file' ? (
            <p
              key={row.url}
              title={pathOf(row.url)}
              className="flex min-w-0 gap-1.5 px-1 pt-2 pb-0.5 font-medium text-xs first:pt-0"
            >
              <span className="truncate">{pathOf(row.url).split('/').at(-1)}</span>
              <span className="shrink-0 text-muted-foreground tabular-nums">{row.count}</span>
            </p>
          ) : (
            <button
              key={`${row.url}:${row.hit.line}`}
              type="button"
              title={row.hit.text}
              onClick={() => onPick(row.url, row.hit.line)}
              className="flex w-full min-w-0 gap-2 rounded-md px-1 py-0.5 text-left font-mono text-xs hover:bg-accent"
            >
              <span className="w-8 shrink-0 text-right text-muted-foreground tabular-nums">{row.hit.line + 1}</span>
              <span className="truncate whitespace-pre">
                <HighlightedText
                  text={row.hit.text}
                  ranges={row.hit.ranges}
                  tokens={colors?.get(hitKey(row.url, row.hit.line))}
                />
              </span>
            </button>
          ),
        )}
      </VList>
    </>
  );
}
