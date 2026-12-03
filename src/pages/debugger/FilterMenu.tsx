import { cn } from 'cn';
import { ListFilter } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';

const MENU_GAP = 8;

/**
 * `count` is shown only while the menu hides something, so a narrowed list never looks complete.
 */
export type FilterMenuProps = { label: string; isNarrowed: boolean; count?: number; children: ReactNode };

export function FilterMenu({ label, isNarrowed, count, children }: FilterMenuProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-label={label}
          title={label}
          className={cn('shrink-0', isNarrowed && 'bg-primary/10 text-primary-ink hover:bg-primary/20')}
        >
          <ListFilter aria-hidden />
          {isNarrowed && count !== undefined && <span className="tabular-nums">{count}</span>}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={MENU_GAP} className="w-auto min-w-40">
        <DropdownMenuLabel>{label}</DropdownMenuLabel>
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
