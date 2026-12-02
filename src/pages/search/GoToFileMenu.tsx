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
import { openFileWith } from './go-to-file.ts';

export type GoToFileMenuProps = {
  path: string;
  line: number | undefined;
};

export function GoToFileMenu({ path, line }: GoToFileMenuProps) {
  const [openers, setOpeners] = useState<{ path: string; list: OpenerInfo[] }>({ path: '', list: [] });
  const list = openers.path === path ? openers.list : [];
  const [defaultOpener] = list;

  useEffect(() => {
    let isCurrent = true;

    openersFor(path)
      .then((found) => {
        if (isCurrent) setOpeners({ path, list: found });
      })
      .catch((error: unknown) =>
        toast.error('Could not list the ways to open this file', { description: String(error) }),
      );

    return () => {
      isCurrent = false;
    };
  }, [path]);

  function copyPath() {
    navigator.clipboard
      .writeText(path)
      .then(() => toast.success('Path copied', { description: path }))
      .catch((error: unknown) => toast.error('Could not copy the path', { description: String(error) }));
  }

  return (
    <div className="flex shrink-0" data-slot="button-group">
      <Button
        type="button"
        size="sm"
        className="rounded-r-none"
        disabled={defaultOpener === undefined}
        title={defaultOpener?.label}
        onClick={() => defaultOpener && openFileWith(defaultOpener, path, line)}
      >
        <SquareArrowOutUpRight aria-hidden />
        Go to file
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            type="button"
            size="icon-sm"
            className="rounded-l-none border-l-primary-foreground/20"
            aria-label="More ways to open"
          >
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-56">
          <DropdownMenuLabel>Open with</DropdownMenuLabel>
          {list.map((opener) => (
            <DropdownMenuItem key={opener.id} onSelect={() => openFileWith(opener, path, line)}>
              {opener.label}
              {opener === defaultOpener && <DropdownMenuShortcut>Enter</DropdownMenuShortcut>}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={copyPath}>
            <Copy aria-hidden />
            Copy path
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
