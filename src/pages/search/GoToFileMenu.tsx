import { ChevronDown, Copy, SquareArrowOutUpRight } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { type OpenerInfo, openersFor } from '@/api/search.ts';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { openFileWith } from './go-to-file.ts';

export type GoToFileMenuProps = {
  path: string;
  line: number | undefined;
};

export function GoToFileMenu({ path, line }: GoToFileMenuProps) {
  const { t, errorText } = useTranslation();
  const [openers, setOpeners] = useState<{ path: string; list: OpenerInfo[] }>({ path: '', list: [] });
  const list = openers.path === path ? openers.list : [];
  const [defaultOpener] = list;

  useEffect(() => {
    let isCurrent = true;

    openersFor(path)
      .then((found) => {
        if (isCurrent) setOpeners({ path, list: found });
      })
      .catch((error: unknown) => toast.error(t('search.goToFile.listFailed'), { description: errorText(error) }));

    return () => {
      isCurrent = false;
    };
  }, [path, t, errorText]);

  function copyPath() {
    navigator.clipboard
      .writeText(path)
      .then(() => toast.success(t('search.goToFile.pathCopied'), { description: path }))
      .catch((error: unknown) => toast.error(t('search.goToFile.copyFailed'), { description: String(error) }));
  }

  return (
    <div className="flex shrink-0" data-slot="button-group">
      <Button
        type="button"
        size="sm"
        className="rounded-r-none"
        disabled={defaultOpener === undefined}
        title={defaultOpener && t(`openers.${defaultOpener.labelKey}`)}
        onClick={() => defaultOpener && openFileWith(defaultOpener, path, line)}
      >
        <SquareArrowOutUpRight aria-hidden />
        {t('search.goToFile.button')}
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            type="button"
            size="icon-sm"
            className="rounded-l-none border-l-primary-foreground/20"
            aria-label={t('search.goToFile.more')}
          >
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-56">
          <DropdownMenuLabel>{t('search.goToFile.openWith')}</DropdownMenuLabel>
          {list.map((opener) => (
            <DropdownMenuItem key={opener.id} onSelect={() => openFileWith(opener, path, line)}>
              {t(`openers.${opener.labelKey}`)}
              {opener === defaultOpener && <DropdownMenuShortcut>Enter</DropdownMenuShortcut>}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={copyPath}>
            <Copy aria-hidden />
            {t('search.goToFile.copyPath')}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
