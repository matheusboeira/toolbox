import { cn } from 'cn';
import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { SearchInput } from '@/components/SearchInput.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PANEL_FIELD } from './panel-classes.ts';

export type SourceSearchBarProps = {
  query: string;
  onQueryChange: (query: string) => void;
  /**
   * Changes on every Ctrl+Shift+F, so pressing it again selects the query again.
   */
  focusKey: number;
  /**
   * Gets the text as typed, which may not have reached `query` yet.
   */
  onSubmit: (query: string) => void;
};

export function SourceSearchBar({ query, onQueryChange, focusKey, onSubmit }: SourceSearchBarProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (focusKey < 0) return;

    inputRef.current?.select();
  }, [focusKey]);

  return (
    <div className="relative">
      <Search aria-hidden className="absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground" />
      <SearchInput
        ref={inputRef}
        value={query}
        onValueChange={onQueryChange}
        onKeyDown={(event) => {
          if (event.key === 'Enter') onSubmit(event.currentTarget.value);
        }}
        placeholder={t('debugger.codeSearch.placeholder')}
        aria-label={t('debugger.codeSearch.label')}
        className={cn(PANEL_FIELD, 'pl-7 font-mono')}
      />
    </div>
  );
}
