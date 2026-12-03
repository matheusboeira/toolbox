import { cn } from 'cn';
import { ExternalLink, Star, X } from 'lucide-react';
import { type MouseEvent, type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { folderOf } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import type { FavoriteFile } from './favorites.ts';
import { MODE_ICONS } from './mode-icons.ts';
import type { RecentSearch } from './recent.ts';

export type ShownFavorite = FavoriteFile & { isMissing: boolean };

export type SearchSuggestionsProps = {
  isOpen: boolean;
  favorites: ShownFavorite[];
  searches: RecentSearch[];
  /**
   * Counts the favorites first, then the searches.
   */
  highlighted: number | undefined;
  onPickFile: (favorite: FavoriteFile) => void;
  onOpenFile: (favorite: FavoriteFile) => void;
  onPickSearch: (search: RecentSearch) => void;
  onRemoveFile: (favorite: FavoriteFile) => void;
  onRemoveSearch: (search: RecentSearch) => void;
  onTogglePin: (search: RecentSearch) => void;
  onClearSearches: () => void;
};

type Shown = { favorites: ShownFavorite[]; searches: RecentSearch[] };

/**
 * Cancelling mousedown keeps the focus in the search box: leaving it would close the list before the click lands.
 */
const keepFocus = (event: MouseEvent) => event.preventDefault();

const shownKey = ({ favorites, searches }: Shown): string =>
  [
    ...favorites.map((favorite) => `${favorite.path}:${favorite.isMissing}`),
    ...searches.map((search) => `${search.mode}:${search.text}:${search.isPinned}`),
  ].join('\n');

export function SearchSuggestions({
  isOpen,
  favorites,
  searches,
  highlighted,
  onPickFile,
  onOpenFile,
  onPickSearch,
  onRemoveFile,
  onRemoveSearch,
  onTogglePin,
  onClearSearches,
}: SearchSuggestionsProps) {
  const { t } = useTranslation();
  const [shown, setShown] = useState<Shown>({ favorites, searches });

  /**
   * While the list fades out it keeps the items it had, instead of collapsing to the header.
   */
  if (isOpen && shownKey(shown) !== shownKey({ favorites, searches })) setShown({ favorites, searches });

  return (
    <div
      inert={!isOpen}
      className={cn(
        'absolute inset-x-0 top-full z-50 mt-2 flex max-h-[min(32rem,70vh)] origin-top flex-col overflow-y-auto rounded-lg border bg-popover p-1 text-popover-foreground shadow-md transition-[opacity,translate,scale,visibility] duration-150 ease-out motion-reduce:transition-none',
        isOpen ? 'visible opacity-100' : 'invisible -translate-y-1 scale-98 opacity-0',
      )}
    >
      {shown.favorites.length > 0 && (
        <>
          <p className="px-2 py-1.5 text-muted-foreground text-xs">{t('search.favorites.title')}</p>
          {shown.favorites.map((favorite, index) => (
            <SuggestionRow
              key={favorite.path}
              isHighlighted={index === highlighted}
              onPick={() => onPickFile(favorite)}
              actions={
                <>
                  <RowAction label={t('search.favorites.openShortcut')} onClick={() => onOpenFile(favorite)}>
                    <ExternalLink aria-hidden />
                  </RowAction>
                  <RowAction
                    label={t('search.favorites.removeNamed', { name: favorite.name })}
                    onClick={() => onRemoveFile(favorite)}
                  >
                    <X aria-hidden />
                  </RowAction>
                </>
              }
            >
              <FileBadge name={favorite.name} className="size-6" />
              <span className={cn('flex min-w-0 flex-col', favorite.isMissing && 'text-muted-foreground line-through')}>
                <span className="truncate">{favorite.name}</span>
                <span className="truncate text-muted-foreground text-xs" title={favorite.path}>
                  {favorite.isMissing ? t('search.favorites.missing') : folderOf(favorite.path)}
                </span>
              </span>
            </SuggestionRow>
          ))}
        </>
      )}
      {shown.searches.length > 0 && (
        <>
          <div className="flex items-center justify-between py-0.5 pr-0.5 pl-2">
            <span className="text-muted-foreground text-xs">{t('search.recent.searches')}</span>
            <Button type="button" variant="ghost" size="xs" onMouseDown={keepFocus} onClick={onClearSearches}>
              {t('search.recent.clear')}
            </Button>
          </div>
          {shown.searches.map((search, index) => {
            const Icon = MODE_ICONS[search.mode];
            const pinLabel = t(search.isPinned ? 'search.recent.unpin' : 'search.recent.pin', { name: search.text });

            return (
              <SuggestionRow
                key={`${search.mode}:${search.text}`}
                isHighlighted={shown.favorites.length + index === highlighted}
                onPick={() => onPickSearch(search)}
                actions={
                  <>
                    <RowAction label={pinLabel} isOn={search.isPinned === true} onClick={() => onTogglePin(search)}>
                      <Star aria-hidden className={cn(search.isPinned && 'fill-current')} />
                    </RowAction>
                    <RowAction
                      label={t('search.recent.remove', { name: search.text })}
                      onClick={() => onRemoveSearch(search)}
                    >
                      <X aria-hidden />
                    </RowAction>
                  </>
                }
              >
                <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
                <span className="truncate font-mono">{search.text}</span>
                <span className="ml-auto shrink-0 text-muted-foreground text-xs">
                  {t(`search.modes.${search.mode}`)}
                </span>
              </SuggestionRow>
            );
          })}
        </>
      )}
    </div>
  );
}

type SuggestionRowProps = { isHighlighted: boolean; onPick: () => void; actions: ReactNode; children: ReactNode };

function SuggestionRow({ isHighlighted, onPick, actions, children }: SuggestionRowProps) {
  return (
    <div className={cn('group/suggestion flex items-center rounded-md hover:bg-accent', isHighlighted && 'bg-accent')}>
      <button
        type="button"
        tabIndex={-1}
        aria-current={isHighlighted || undefined}
        onMouseDown={keepFocus}
        onClick={onPick}
        className="flex min-w-0 flex-1 items-center gap-2.5 px-2 py-1.5 text-left text-sm"
      >
        {children}
      </button>
      <span className="mr-1 flex gap-0.5">{actions}</span>
    </div>
  );
}

type RowActionProps = { label: string; isOn?: boolean; onClick: () => void; children: ReactNode };

function RowAction({ label, isOn = false, onClick, children }: RowActionProps) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-xs"
      tabIndex={-1}
      aria-label={label}
      aria-pressed={isOn || undefined}
      title={label}
      className={cn(isOn ? 'text-primary-ink' : 'opacity-0 group-hover/suggestion:opacity-100')}
      onMouseDown={keepFocus}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}
