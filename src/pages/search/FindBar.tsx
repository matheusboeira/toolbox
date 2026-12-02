import { ChevronDown, ChevronUp, Search, X } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

export type FindBarProps = {
  /**
   * Changes on every Ctrl+F, so pressing it again while the bar is open selects the query again.
   */
  focusKey: number;
  query: string;
  total: number;
  current: number | undefined;
  onQueryChange: (query: string) => void;
  onNext: () => void;
  onPrevious: () => void;
  onClose: () => void;
};

export function FindBar({ focusKey, query, total, current, onQueryChange, onNext, onPrevious, onClose }: FindBarProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);
  const hasQuery = query !== '';

  useEffect(() => {
    if (focusKey < 0) return;

    inputRef.current?.select();
  }, [focusKey]);

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
      return;
    }

    if (event.key !== 'Enter') return;

    event.preventDefault();
    if (event.shiftKey) onPrevious();
    else onNext();
  }

  return (
    <search className="flex items-center gap-2 border-t bg-card px-3 py-1.5">
      <Search aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <input
        ref={inputRef}
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        onKeyDown={handleKey}
        onFocus={(event) => event.target.select()}
        aria-label={t('search.find.label')}
        placeholder={t('search.find.placeholder')}
        spellCheck={false}
        className="h-7 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
      />
      <span aria-live="polite" className="shrink-0 font-mono text-muted-foreground text-xs tabular-nums">
        {hasQuery &&
          (current === undefined ? t('search.find.none') : t('search.find.count', { current: current + 1, total }))}
      </span>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        aria-label={t('search.find.previous')}
        title={t('search.find.previous')}
        disabled={total === 0}
        onClick={onPrevious}
      >
        <ChevronUp aria-hidden />
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        aria-label={t('search.find.next')}
        title={t('search.find.next')}
        disabled={total === 0}
        onClick={onNext}
      >
        <ChevronDown aria-hidden />
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        aria-label={t('search.find.close')}
        title={t('search.find.close')}
        onClick={onClose}
      >
        <X aria-hidden />
      </Button>
    </search>
  );
}
