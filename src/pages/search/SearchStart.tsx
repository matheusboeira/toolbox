import { History, type LucideIcon, Star } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { folderOf } from '@/lib/format.ts';
import { FileBadge } from './FileBadge.tsx';
import type { FavoriteFile } from './favorites.ts';
import { MODE_ICONS } from './mode-icons.ts';
import { OpenFileButton } from './OpenFileButton.tsx';
import type { RecentSearch } from './recent.ts';

export type SearchStartProps = {
  favorites: FavoriteFile[];
  searches: RecentSearch[];
  onPickFile: (favorite: FavoriteFile) => void;
  onOpenFile: (favorite: FavoriteFile) => void;
  onPickSearch: (search: RecentSearch) => void;
};

/**
 * What the page shows before a search: where to start again.
 */
export function SearchStart({ favorites, searches, onPickFile, onOpenFile, onPickSearch }: SearchStartProps) {
  const { t } = useTranslation();

  return (
    <section
      aria-label={t('search.start.label')}
      className="grid min-h-0 grid-cols-1 gap-4 max-md:overflow-y-auto md:grid-cols-2"
    >
      <StartCard icon={History} title={t('search.recent.searches')}>
        {searches.length === 0 ? (
          <EmptyCard icon={History} title={t('search.start.noSearches')} hint={t('search.start.searchesHint')} />
        ) : (
          searches.map((search) => (
            <RecentRow key={`${search.mode}:${search.text}`} search={search} onPick={() => onPickSearch(search)} />
          ))
        )}
      </StartCard>
      <StartCard icon={Star} title={t('search.favorites.title')} aside={favorites.length || undefined}>
        {favorites.length === 0 ? (
          <EmptyCard icon={Star} title={t('search.start.noFavorites')} hint={t('search.start.favoritesHint')} />
        ) : (
          favorites.map((favorite) => (
            <FavoriteRow
              key={favorite.path}
              favorite={favorite}
              onPick={() => onPickFile(favorite)}
              onOpen={() => onOpenFile(favorite)}
            />
          ))
        )}
      </StartCard>
    </section>
  );
}

type StartCardProps = { icon: LucideIcon; title: string; aside?: ReactNode; children: ReactNode };

function StartCard({ icon: Icon, title, aside, children }: StartCardProps) {
  return (
    <div className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card">
      <h2 className="flex h-11 shrink-0 items-center gap-2 border-b px-4 font-semibold text-sm">
        <Icon aria-hidden className="size-4 text-muted-foreground" />
        {title}
        {aside !== undefined && (
          <span className="ml-auto font-normal text-muted-foreground text-xs tabular-nums">{aside}</span>
        )}
      </h2>
      <div className="flex min-h-0 flex-1 flex-col gap-px overflow-y-auto p-1.5">{children}</div>
    </div>
  );
}

function EmptyCard({ icon: Icon, title, hint }: { icon: LucideIcon; title: string; hint: string }) {
  return (
    <div className="m-auto flex max-w-72 flex-col items-center gap-1 px-6 py-10 text-center text-muted-foreground">
      <span className="mb-2 grid size-11 place-items-center rounded-xl bg-muted">
        <Icon aria-hidden className="size-5" />
      </span>
      <span className="font-medium text-foreground">{title}</span>
      <span>{hint}</span>
    </div>
  );
}

function RecentRow({ search, onPick }: { search: RecentSearch; onPick: () => void }) {
  const { t } = useTranslation();
  const Icon = MODE_ICONS[search.mode];
  const modeName = t(`search.modes.${search.mode}`);

  return (
    <StartRow title={`${search.text} · ${modeName}`} onPick={onPick}>
      <span className="grid size-7 shrink-0 place-items-center rounded-md bg-muted text-muted-foreground">
        <Icon aria-hidden className="size-3.5" />
      </span>
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate font-mono">{search.text}</span>
        <span className="truncate text-muted-foreground text-xs">{modeName}</span>
      </span>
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

type FavoriteRowProps = { favorite: FavoriteFile; onPick: () => void; onOpen: () => void };

function FavoriteRow({ favorite, onPick, onOpen }: FavoriteRowProps) {
  const { t } = useTranslation();

  return (
    <div className="group relative flex flex-col">
      <StartRow title={favorite.path} onPick={onPick}>
        <FileBadge name={favorite.name} />
        <span className="flex min-w-0 flex-col pr-8">
          <span className="truncate">{favorite.name}</span>
          <span className="truncate text-muted-foreground text-xs">{folderOf(favorite.path)}</span>
        </span>
      </StartRow>
      <OpenFileButton label={t('search.favorites.open')} isShown={false} onOpen={onOpen} />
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
