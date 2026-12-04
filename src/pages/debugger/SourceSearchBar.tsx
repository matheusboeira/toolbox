import { cn } from 'cn';
import { Search } from 'lucide-react';
import { useEffect, useRef } from 'react';
import type { ContentOptions } from '@/api/search.ts';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { OPTION_TOGGLES } from '../search/SearchBar.tsx';
import { PANEL_FIELD } from './panel-classes.ts';
import type { SearchTarget } from './search-sources.ts';

export type SourceSearchBarProps = {
  query: string;
  onQueryChange: (query: string) => void;
  options: ContentOptions;
  onOptionsChange: (options: ContentOptions) => void;
  /**
   * Changes on every Ctrl+Shift+F, so pressing it again selects the query again.
   */
  focusKey: number;
  target: { value: SearchTarget; onChange: (target: SearchTarget) => void };
  /**
   * Gets the text as typed, which may not have reached `query` yet.
   */
  onSubmit: (query: string) => void;
};

export function SourceSearchBar({
  query,
  onQueryChange,
  options,
  onOptionsChange,
  focusKey,
  target,
  onSubmit,
}: SourceSearchBarProps) {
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
        placeholder={t(`debugger.codeSearch.placeholders.${target.value}`)}
        aria-label={t('debugger.codeSearch.label')}
        className={cn(PANEL_FIELD, 'pr-[4.75rem] pl-7 font-mono')}
        pendingClassName="right-[4.75rem]"
      />
      <fieldset
        aria-label={t('search.options.label')}
        className="absolute top-1/2 right-0.5 flex -translate-y-1/2 gap-0.5"
      >
        {OPTION_TOGGLES.map(({ option, label }) => (
          <Toggle
            key={option}
            size="sm"
            title={t(`search.options.${option}`)}
            aria-label={t(`search.options.${option}`)}
            pressed={options[option]}
            disabled={target.value === 'name'}
            onPressedChange={(isPressed) => onOptionsChange({ ...options, [option]: isPressed })}
            className="h-5 min-w-5 px-1 font-mono text-[0.7rem] data-[state=on]:bg-primary/20 data-[state=on]:text-primary-ink"
          >
            {label}
          </Toggle>
        ))}
      </fieldset>
    </div>
  );
}
