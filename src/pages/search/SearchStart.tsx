import { Star } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { folderOf } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import type { FavoriteFile } from './favorites.ts';
import { MODE_ICONS } from './mode-icons.ts';
import { OpenFileButton } from './OpenFileButton.tsx';
import type { RecentSearch } from './recent.ts';

const MAX_START_ITEMS = 5;

export type SearchStartProps = {
  favorites: FavoriteFile[];
  searches: RecentSearch[];
  rootCount: number;
  onPickFile: (favorite: FavoriteFile) => void;
  onOpenFile: (favorite: FavoriteFile) => void;
  onPickSearch: (search: RecentSearch) => void;
  onShowAll: () => void;
};

export function SearchStart({
  favorites,
  searches,
  rootCount,
  onPickFile,
  onOpenFile,
  onPickSearch,
  onShowAll,
}: SearchStartProps) {
  const { t } = useTranslation();
  const hasMore = favorites.length > MAX_START_ITEMS || searches.length > MAX_START_ITEMS;

  return (
    <section
      aria-label={t('search.results.label')}
      className="mx-auto flex w-full max-w-xl flex-col gap-5 self-start pt-6"
    >
      <p className="text-center text-muted-foreground text-sm">
        {t('search.results.empty.noQuery', { count: rootCount })}
      </p>
      {searches.length > 0 && (
        <StartList title={t('search.recent.searches')}>
          {searches.slice(0, MAX_START_ITEMS).map((search) => (
            <RecentRow key={`${search.mode}:${search.text}`} search={search} onPick={() => onPickSearch(search)} />
          ))}
        </StartList>
      )}
      {favorites.length > 0 && (
        <StartList title={t('search.favorites.title')}>
          {favorites.slice(0, MAX_START_ITEMS).map((favorite) => (
            <div key={favorite.path} className="group relative flex flex-col">
              <StartRow title={favorite.path} onPick={() => onPickFile(favorite)}>
                <FileBadge name={favorite.name} className="size-6" />
                <span className="flex min-w-0 flex-col pr-8">
                  <span className="truncate">{favorite.name}</span>
                  <span className="truncate text-muted-foreground text-xs">{folderOf(favorite.path)}</span>
                </span>
              </StartRow>
              <OpenFileButton label={t('search.favorites.open')} isShown={false} onOpen={() => onOpenFile(favorite)} />
            </div>
          ))}
        </StartList>
      )}
      {hasMore && (
        <button type="button" className="self-center text-primary-ink text-xs hover:underline" onClick={onShowAll}>
          {t('search.history.showAll')}
        </button>
      )}
    </section>
  );
}

function RecentRow({ search, onPick }: { search: RecentSearch; onPick: () => void }) {
  const { t } = useTranslation();
  const Icon = MODE_ICONS[search.mode];

  return (
    <StartRow title={`${search.text} · ${t(`search.modes.${search.mode}`)}`} onPick={onPick}>
      <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1 truncate font-mono">{search.text}</span>
      {search.isPinned && (
        <Star
          role="img"
          aria-label={t('search.recent.pinned')}
          className="size-3.5 shrink-0 fill-current text-primary-ink"
        />
      )}
    </StartRow>
  );
}

function StartList({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-px">
      <p className="px-2 pb-1 text-muted-foreground text-xs">{title}</p>
      {children}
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
