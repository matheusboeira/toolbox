import { FileSearch, Search, TextSearch } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { ButtonGroup } from '@/components/ui/button-group.tsx';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

export const SOURCE_SEARCH_MODES = ['files', 'code'] as const;

const MODE_ICONS = { files: FileSearch, code: TextSearch } as const;

export type SourceSearchBarProps = {
  mode: SourceSearchMode;
  onModeChange: (mode: SourceSearchMode) => void;
  query: string;
  onQueryChange: (query: string) => void;
  /**
   * Changes on every Ctrl+Shift+F, so pressing it again selects the query again.
   */
  focusKey: number;
};

export function SourceSearchBar({ mode, onModeChange, query, onQueryChange, focusKey }: SourceSearchBarProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (focusKey < 0) return;

    inputRef.current?.select();
  }, [focusKey]);

  return (
    <div className="flex items-center gap-2">
      <ButtonGroup aria-label={t('debugger.sourceSearch.modes')} className="shrink-0">
        {SOURCE_SEARCH_MODES.map((option) => {
          const Icon = MODE_ICONS[option];

          return (
            <Button
              key={option}
              type="button"
              variant={option === mode ? 'secondary' : 'outline'}
              aria-pressed={option === mode}
              onClick={() => {
                onModeChange(option);
                inputRef.current?.focus();
              }}
            >
              <Icon aria-hidden />
              {t(`debugger.sourceSearch.${option}.mode`)}
            </Button>
          );
        })}
      </ButtonGroup>
      <div className="relative min-w-0 flex-1">
        <Search aria-hidden className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input
          ref={inputRef}
          type="search"
          value={query}
          onChange={(event) => onQueryChange(event.target.value)}
          placeholder={t(`debugger.sourceSearch.${mode}.placeholder`)}
          aria-label={t(`debugger.sourceSearch.${mode}.placeholder`)}
          spellCheck={false}
          autoComplete="off"
          className="pl-8 font-mono"
        />
      </div>
    </div>
  );
}

export type SourceSearchMode = (typeof SOURCE_SEARCH_MODES)[number];
