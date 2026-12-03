import { cn } from 'cn';
import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PANEL_FIELD } from './panel-classes.ts';

export type SourceSearchBarProps = {
  query: string;
  onQueryChange: (query: string) => void;
  /**
   * Changes on every Ctrl+Shift+F, so pressing it again selects the query again.
   */
  focusKey: number;
  onSubmit: () => void;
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
        className={cn(PANEL_FIELD, 'pl-7 font-mono')}
      />
    </div>
  );
}
