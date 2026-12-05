import { Folder, Plus, X } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { SearchRoot } from './useSearchRoots.ts';

export type SearchFoldersProps = {
  roots: SearchRoot[];
  onToggle: (path: string) => void;
  onRemove: (path: string) => void;
  onAdd: () => void;
  /**
   * How many of the files found each folder holds, while results show.
   */
  filesPerRoot: ReadonlyMap<string, number> | undefined;
};

const folderName = (path: string): string => path.split('\\').pop() || path;

/**
 * The folders searched, one click away to turn on or off, each with how many of the files found it holds.
 */
export function SearchFolders({ roots, onToggle, onRemove, onAdd, filesPerRoot }: SearchFoldersProps) {
  const { t } = useTranslation();

  return (
    <ul aria-label={t('search.roots.label')} className="flex flex-wrap items-center gap-1.5">
      {roots.length === 0 && <li className="text-muted-foreground text-sm">{t('search.roots.empty')}</li>}
      {roots.map((root) => (
        <li
          key={root.path}
          className="group/root flex min-w-0 items-center rounded-lg border has-data-[state=on]:bg-selected"
        >
          <Toggle
            size="sm"
            pressed={root.isOn}
            onPressedChange={() => onToggle(root.path)}
            title={root.path}
            className="h-6.5 min-w-0 max-w-64 rounded-r-none pr-1 text-muted-foreground data-[state=on]:bg-transparent data-[state=on]:text-foreground"
          >
            <Folder aria-hidden />
            <span className="truncate">{folderName(root.path)}</span>
            {root.isOn && filesPerRoot !== undefined && (
              <span className="text-muted-foreground text-xs tabular-nums">{filesPerRoot.get(root.path) ?? 0}</span>
            )}
          </Toggle>
          <Button
            type="button"
            variant="ghost"
            size="icon-xs"
            aria-label={t('search.roots.remove', { path: root.path })}
            title={t('search.roots.remove', { path: root.path })}
            className="mr-0.5 opacity-0 focus-visible:opacity-100 group-hover/root:opacity-100"
            onClick={() => onRemove(root.path)}
          >
            <X aria-hidden />
          </Button>
        </li>
      ))}
      <li>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('search.roots.add')}
          title={t('search.roots.add')}
          onClick={onAdd}
        >
          <Plus aria-hidden />
        </Button>
      </li>
      <li className="ml-auto min-w-0 truncate text-muted-foreground text-xs" title={t('search.roots.skipped')}>
        {t('search.roots.skipped')}
      </li>
    </ul>
  );
}
