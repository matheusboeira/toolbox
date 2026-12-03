import { Star } from 'lucide-react';
import type { ReactNode } from 'react';
import { Kbd } from '@/components/ui/kbd.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { folderOf } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import type { FavoriteFile } from './favorites.ts';
import type { RecentSearch } from './recent.ts';

const MAX_START_ITEMS = 5;

export type SearchStartProps = {
  favorites: FavoriteFile[];
  searches: RecentSearch[];
  onPickFile: (favorite: FavoriteFile) => void;
  onPickSearch: (search: RecentSearch) => void;
  onShowAll: () => void;
};

export function SearchStart({ favorites, searches, onPickFile, onPickSearch, onShowAll }: SearchStartProps) {
  const { t } = useTranslation();
  const hasHistory = favorites.length > 0 || searches.length > 0;
  const hasMore = favorites.length > MAX_START_ITEMS || searches.length > MAX_START_ITEMS;

  return (
    <section
      aria-label={t('search.results.label')}
      className="flex flex-col items-center gap-5 self-start rounded-xl border bg-card px-6 py-7"
    >
      <p className="text-muted-foreground text-sm">{t('search.results.empty.noQuery')}</p>
      {hasHistory && (
        <div className="grid w-full max-w-4xl grid-cols-1 gap-6 md:grid-cols-2">
          <StartList title={t('search.favorites.title')} isEmpty={favorites.length === 0}>
            {favorites.slice(0, MAX_START_ITEMS).map((favorite) => (
              <StartRow key={favorite.path} title={favorite.path} onPick={() => onPickFile(favorite)}>
                <FileBadge name={favorite.name} className="size-6" />
                <span className="flex min-w-0 flex-col">
                  <span className="truncate">{favorite.name}</span>
                  <span className="truncate text-muted-foreground text-xs">{folderOf(favorite.path)}</span>
                </span>
              </StartRow>
            ))}
          </StartList>
          <StartList title={t('search.recent.searches')} isEmpty={searches.length === 0}>
            {searches.slice(0, MAX_START_ITEMS).map((search) => (
              <StartRow key={`${search.mode}:${search.text}`} title={search.text} onPick={() => onPickSearch(search)}>
                <span className="flex w-4 shrink-0 justify-center text-primary-ink">
                  {search.isPinned && <Star aria-hidden className="size-3.5 fill-current" />}
                </span>
                <span className="truncate font-mono">{search.text}</span>
                <span className="ml-auto shrink-0 text-muted-foreground text-xs">
                  {t(`search.modes.${search.mode}`)}
                </span>
              </StartRow>
            ))}
          </StartList>
        </div>
      )}
      {hasMore && (
        <button type="button" className="text-primary-ink text-xs hover:underline" onClick={onShowAll}>
          {t('search.history.showAll')}
        </button>
      )}
      <p className="flex flex-wrap justify-center gap-x-4 gap-y-1 text-muted-foreground text-xs">
        <span>
          <Kbd>Ctrl K</Kbd> {t('search.results.keys.search')}
        </span>
        <span>
          <Kbd>↓</Kbd> {t('search.results.keys.history')}
        </span>
        <span>
          <Kbd>Tab</Kbd> {t('search.results.keys.accept')}
        </span>
      </p>
    </section>
  );
}

type StartListProps = { title: string; isEmpty: boolean; children: ReactNode };

function StartList({ title, isEmpty, children }: StartListProps) {
  const { t } = useTranslation();

  return (
    <div className="flex min-w-0 flex-col gap-px">
      <p className="px-2 pb-1 text-muted-foreground text-xs">{title}</p>
      {isEmpty ? <p className="px-2 py-1.5 text-muted-foreground text-sm">{t('search.history.none')}</p> : children}
    </div>
  );
}

type StartRowProps = { title: string; onPick: () => void; children: ReactNode };

function StartRow({ title, onPick, children }: StartRowProps) {
  return (
    <button
      type="button"
      title={title}
      onClick={onPick}
      className="flex min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 text-left text-sm hover:bg-accent"
    >
      {children}
    </button>
  );
}
