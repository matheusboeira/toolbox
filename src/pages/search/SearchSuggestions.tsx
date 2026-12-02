import { cn } from 'cn';
import { X } from 'lucide-react';
import { type MouseEvent, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { MODE_ICONS } from './mode-icons.ts';
import type { RecentSearch } from './recent.ts';

export type SearchSuggestionsProps = {
  isOpen: boolean;
  suggestions: RecentSearch[];
  highlighted: number | undefined;
  onPick: (search: RecentSearch) => void;
  onRemove: (search: RecentSearch) => void;
  onClear: () => void;
};

/**
 * Cancelling mousedown keeps the focus in the search box: leaving it would close the list before the click lands.
 */
const keepFocus = (event: MouseEvent) => event.preventDefault();

const listKey = (list: readonly RecentSearch[]): string =>
  list.map((search) => `${search.mode}:${search.text}`).join('\n');

export function SearchSuggestions({
  isOpen,
  suggestions,
  highlighted,
  onPick,
  onRemove,
  onClear,
}: SearchSuggestionsProps) {
  const { t } = useTranslation();
  const [shown, setShown] = useState(suggestions);

  /**
   * While the list fades out it keeps the items it had, instead of collapsing to the header.
   */
  if (isOpen && listKey(shown) !== listKey(suggestions)) setShown(suggestions);

  return (
    <div
      inert={!isOpen}
      className={cn(
        'absolute inset-x-0 top-full z-50 mt-2 flex origin-top flex-col rounded-lg border bg-popover p-1 text-popover-foreground shadow-md transition-[opacity,translate,scale,visibility] duration-150 ease-out motion-reduce:transition-none',
        isOpen ? 'visible opacity-100' : 'invisible -translate-y-1 scale-98 opacity-0',
      )}
    >
      <div className="flex items-center justify-between py-0.5 pr-0.5 pl-2">
        <span className="text-muted-foreground text-xs">{t('search.recent.searches')}</span>
        <Button type="button" variant="ghost" size="xs" onMouseDown={keepFocus} onClick={onClear}>
          {t('search.recent.clear')}
        </Button>
      </div>
      {shown.map((search, index) => {
        const Icon = MODE_ICONS[search.mode];

        return (
          <div
            key={`${search.mode}:${search.text}`}
            className={cn(
              'group/suggestion flex items-center rounded-md hover:bg-accent',
              index === highlighted && 'bg-accent',
            )}
          >
            <button
              type="button"
              tabIndex={-1}
              aria-current={index === highlighted || undefined}
              onMouseDown={keepFocus}
              onClick={() => onPick(search)}
              className="flex min-w-0 flex-1 items-center gap-2.5 px-2 py-1.5 text-left text-sm"
            >
              <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              <span className="truncate font-mono">{search.text}</span>
              <span className="ml-auto shrink-0 text-muted-foreground text-xs">{t(`search.modes.${search.mode}`)}</span>
            </button>
            <Button
              type="button"
              variant="ghost"
              size="icon-xs"
              tabIndex={-1}
              aria-label={t('search.recent.remove', { name: search.text })}
              className="mr-1 opacity-0 group-hover/suggestion:opacity-100"
              onMouseDown={keepFocus}
              onClick={() => onRemove(search)}
            >
              <X aria-hidden />
            </Button>
          </div>
        );
      })}
    </div>
  );
}
