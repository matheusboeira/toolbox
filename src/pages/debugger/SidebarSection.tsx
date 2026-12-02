import { cn } from 'cn';
import { ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { usePanelOpen } from './usePanelOpen.ts';

export type SidebarSectionProps = {
  id: string;
  title: string;
  count: number | undefined;
  action?: ReactNode;
  children: ReactNode;
};

export function SidebarSection({ id, title, count, action, children }: SidebarSectionProps) {
  const [isOpen, toggle] = usePanelOpen(`toolbox.debugger.sections.${id}`);

  return (
    <section aria-label={title} className="flex flex-col gap-1">
      <div className="flex items-center gap-1">
        <button
          type="button"
          aria-expanded={isOpen}
          onClick={toggle}
          className="flex min-w-0 flex-1 items-center gap-1 rounded-md py-0.5 text-left font-medium text-muted-foreground hover:text-foreground"
        >
          <ChevronRight aria-hidden className={cn('size-3.5 shrink-0 transition-transform', isOpen && 'rotate-90')} />
          <span className="truncate">{title}</span>
          {count !== undefined && <span className="ml-auto pl-2 tabular-nums">{count}</span>}
        </button>
        {action}
      </div>
      {isOpen && children}
    </section>
  );
}
