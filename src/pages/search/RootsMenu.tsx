import { Folder, Plus, X } from 'lucide-react';
import { useId } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { SearchRoot } from './useSearchRoots.ts';

export type RootsMenuProps = {
  roots: SearchRoot[];
  onToggle: (path: string) => void;
  onRemove: (path: string) => void;
  onAdd: () => void;
};

const folderName = (path: string): string => path.split('\\').pop() || path;

export function RootsMenu({ roots, onToggle, onRemove, onAdd }: RootsMenuProps) {
  const { t } = useTranslation();
  const baseId = useId();
  const onCount = roots.filter((root) => root.isOn).length;
  const summary = t('search.roots.summary', { on: onCount, total: roots.length });

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button type="button" variant="outline" className="shrink-0" aria-label={summary} title={summary}>
          <Folder aria-hidden />
          <span className="max-lg:hidden">{t('search.roots.button')}</span>
          <span className="rounded-full bg-muted px-1.5 font-mono text-muted-foreground text-xs tabular-nums">
            {onCount}
          </span>
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" sideOffset={8} className="w-96 gap-0 p-0">
        <p className="border-b px-3 py-2 text-muted-foreground text-xs">{t('search.roots.label')}</p>
        {roots.length === 0 ? (
          <p className="px-3 py-4 text-muted-foreground text-sm">{t('search.roots.empty')}</p>
        ) : (
          <ul className="flex max-h-72 flex-col overflow-y-auto p-1">
            {roots.map((root, index) => {
              const id = `${baseId}-${index}`;

              return (
                <li
                  key={root.path}
                  className="group/root flex items-center gap-2.5 rounded-md px-2 py-1.5 hover:bg-accent"
                >
                  <Checkbox id={id} checked={root.isOn} onCheckedChange={() => onToggle(root.path)} />
                  <label htmlFor={id} className="flex min-w-0 flex-1 cursor-pointer flex-col">
                    <span className="truncate font-medium text-sm">{folderName(root.path)}</span>
                    <span className="truncate text-muted-foreground text-xs" title={root.path}>
                      {root.path}
                    </span>
                  </label>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label={t('search.roots.remove', { path: root.path })}
                    title={t('search.roots.remove', { path: root.path })}
                    className="opacity-0 focus-visible:opacity-100 group-hover/root:opacity-100"
                    onClick={() => onRemove(root.path)}
                  >
                    <X aria-hidden />
                  </Button>
                </li>
              );
            })}
          </ul>
        )}
        <div className="border-t p-1">
          <Button type="button" variant="ghost" size="sm" className="w-full justify-start" onClick={onAdd}>
            <Plus aria-hidden />
            {t('search.roots.add')}
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  );
}
