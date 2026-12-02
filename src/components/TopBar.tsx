import { ThemeToggle } from '@/components/ThemeToggle.tsx';
import { type AppPage, PAGE_METAS } from '@/lib/app-pages.ts';

export type TopBarProps = {
  page: AppPage;
};

export function TopBar({ page }: TopBarProps) {
  return (
    <div className="flex items-center justify-between gap-3 border-border border-b px-4 py-3 md:px-6">
      <p className="flex min-w-0 items-center gap-2 text-sm">
        <span className="hidden text-muted-foreground text-xs xl:inline">Toolbox</span>
        <span aria-hidden className="hidden text-muted-foreground xl:inline">
          /
        </span>
        <span className="truncate font-medium">{PAGE_METAS[page].title}</span>
      </p>
      <div className="flex min-w-0 items-center gap-2">
        <ThemeToggle />
      </div>
    </div>
  );
}
