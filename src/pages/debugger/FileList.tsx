import { cn } from 'cn';
import { VList } from 'virtua';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isLibrarySource, pathOf, type Source } from './scripts.ts';

export type FileListProps = {
  sources: ReadonlyMap<string, Source>;
  filter: string;
  shownUrl: string | undefined;
  onPick: (url: string) => void;
};

export function FileList({ sources, filter, shownUrl, onPick }: FileListProps) {
  const { t } = useTranslation();
  const wanted = filter.trim().toLowerCase();
  const shown = [...sources.keys()]
    .filter((url) => !isLibrarySource(url) && pathOf(url).toLowerCase().includes(wanted))
    .sort((left, right) => pathOf(left).localeCompare(pathOf(right)));

  if (shown.length === 0) {
    return <p className="p-2 text-muted-foreground text-xs">{t('debugger.sources.empty')}</p>;
  }

  return (
    <VList className="min-h-0 flex-1">
      {shown.map((url) => {
        const path = pathOf(url);

        return (
          <button
            key={url}
            type="button"
            title={path}
            onClick={() => onPick(url)}
            className={cn(
              'flex w-full flex-col rounded-md px-2 py-1 text-left text-xs hover:bg-accent',
              url === shownUrl && 'bg-accent',
            )}
          >
            <span className="truncate font-medium">{path.split('/').at(-1)}</span>
            <span className="truncate text-muted-foreground">{path}</span>
          </button>
        );
      })}
    </VList>
  );
}
