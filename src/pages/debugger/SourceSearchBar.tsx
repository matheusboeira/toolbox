import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { SourceSearch } from './search-sources.ts';

export type SourceSearchBarProps = {
  query: string;
  onQueryChange: (query: string) => void;
  /**
   * Changes on every Ctrl+Shift+F, so pressing it again selects the query again.
   */
  focusKey: number;
  /**
   * Counted at the input's end; undefined until a search has run.
   */
  search: SourceSearch | undefined;
  onSubmit: () => void;
};

export function SourceSearchBar({ query, onQueryChange, focusKey, search, onSubmit }: SourceSearchBarProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (focusKey < 0) return;

    inputRef.current?.select();
  }, [focusKey]);

  return (
    <div className="relative">
      <Search aria-hidden className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
      <Input
        ref={inputRef}
        type="search"
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter') onSubmit();
        }}
        placeholder={t('debugger.codeSearch.placeholder')}
        aria-label={t('debugger.codeSearch.label')}
        spellCheck={false}
        autoComplete="off"
        className="pr-44 pl-8 font-mono"
      />
      {search !== undefined && (
        <span className="pointer-events-none absolute top-1/2 right-3 max-w-40 -translate-y-1/2 truncate text-muted-foreground text-xs">
          {t('debugger.codeSearch.summary', { count: search.hitCount, files: search.files.length })}
        </span>
      )}
    </div>
  );
}
