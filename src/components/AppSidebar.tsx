import { cn } from 'cn';
import { PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import { ThemeToggle } from '@/components/ThemeToggle.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useSidebarCollapse } from '@/components/useSidebarCollapse.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, PAGE_ICONS } from '@/lib/app-pages.ts';
import { version } from '../../package.json';

export type AppSidebarProps = {
  page: AppPage;
  livePages: ReadonlySet<AppPage>;
};

type SidebarLinkProps = {
  page: AppPage;
  isCurrent: boolean;
  isCollapsed: boolean;
  isLive: boolean;
};

function SidebarLink({ page, isCurrent, isCollapsed, isLive }: SidebarLinkProps) {
  const { t } = useTranslation();
  const Icon = PAGE_ICONS[page];
  const title = t(`pages.${page}.title`);
  const label = isLive ? `${title} · ${t('app.live')}` : title;

  const link = (
    <a
      href={`#${page}`}
      aria-current={isCurrent ? 'page' : undefined}
      aria-label={isCollapsed || isLive ? label : undefined}
      className={cn(
        'relative flex items-center gap-2.5 rounded-lg py-1.5 text-sm transition-colors',
        isCollapsed ? 'justify-center px-1.5' : 'px-2',
        isCurrent
          ? 'bg-card font-medium text-card-foreground ring-1 ring-primary/40'
          : 'text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-foreground',
      )}
    >
      <span className="relative flex size-7 shrink-0 items-center justify-center">
        <Icon aria-hidden className="size-4" />
        {isLive && (
          <span
            aria-hidden
            className="absolute right-0.5 bottom-0.5 size-2 rounded-full bg-running ring-2 ring-sidebar"
          />
        )}
      </span>
      {!isCollapsed && <span className="truncate">{title}</span>}
    </a>
  );

  if (!isCollapsed) return link;

  return (
    <Tooltip>
      <TooltipTrigger asChild>{link}</TooltipTrigger>
      <TooltipContent side="right">{label}</TooltipContent>
    </Tooltip>
  );
}

export function AppSidebar({ page, livePages }: AppSidebarProps) {
  const { t } = useTranslation();
  const { isCollapsed, isNarrow, toggle } = useSidebarCollapse();
  const toggleLabel = t(isCollapsed ? 'app.sidebar.expand' : 'app.sidebar.collapse');
  const ToggleIcon = isCollapsed ? PanelLeftOpen : PanelLeftClose;

  return (
    <aside
      className={cn(
        'flex shrink-0 flex-col gap-5 overflow-y-auto overflow-x-hidden border-sidebar-border border-r bg-sidebar py-4 text-sidebar-foreground transition-[width] duration-200 ease-out motion-reduce:transition-none',
        isCollapsed ? 'w-16 px-3' : 'w-76 px-4',
      )}
    >
      <div className={cn('flex items-center gap-3', !isCollapsed && 'px-1')}>
        <img src="/favicon.png" alt={isCollapsed ? t('app.title') : ''} className="size-10 shrink-0" />
        {!isCollapsed && (
          <div className="flex min-w-0 flex-col">
            <span className="font-semibold">{t('app.title')}</span>
            <span className="truncate text-muted-foreground text-xs">{t('app.subtitle')}</span>
          </div>
        )}
      </div>
      <nav aria-label={t('app.utilities')} className="flex flex-1 flex-col gap-0.5">
        {!isCollapsed && <p className="px-2 pb-1.5 text-muted-foreground text-xs">{t('app.utilities')}</p>}
        {APP_PAGES.map((option) => (
          <SidebarLink
            key={option}
            page={option}
            isCurrent={option === page}
            isCollapsed={isCollapsed}
            isLive={livePages.has(option)}
          />
        ))}
      </nav>
      <div className={cn('flex items-center gap-2', isCollapsed ? 'flex-col' : 'justify-between px-1')}>
        {!isCollapsed && <span className="font-mono text-muted-foreground text-xs">v{version}</span>}
        <div className={cn('flex items-center gap-1', isCollapsed && 'flex-col')}>
          <ThemeToggle />
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={toggleLabel}
            title={toggleLabel}
            disabled={isNarrow}
            className="text-muted-foreground"
            onClick={toggle}
          >
            <ToggleIcon aria-hidden />
          </Button>
        </div>
      </div>
    </aside>
  );
}
