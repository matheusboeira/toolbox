import { cn } from 'cn';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, PAGE_METAS } from '@/lib/app-pages.ts';
import { version } from '../../package.json';

const SIDEBAR_GROUPS = [
  { label: 'app.utilities', isBuilt: true },
  { label: 'app.soon', isBuilt: false },
] as const;

export type AppSidebarProps = {
  page: AppPage;
};

type SidebarLinkProps = {
  page: AppPage;
  isCurrent: boolean;
};

function SidebarLink({ page, isCurrent }: SidebarLinkProps) {
  const { t } = useTranslation();
  const { icon: Icon, isBuilt } = PAGE_METAS[page];

  return (
    <a
      href={`#${page}`}
      aria-current={isCurrent ? 'page' : undefined}
      className={cn(
        'relative flex items-center gap-2.5 rounded-lg px-2 py-1.5 text-sm transition-colors',
        isCurrent
          ? 'bg-card font-medium text-card-foreground ring-1 ring-primary/30'
          : 'text-muted-foreground hover:bg-sidebar-accent/50 hover:text-sidebar-foreground',
      )}
    >
      <span className="flex size-7 shrink-0 items-center justify-center">
        <Icon aria-hidden className="size-4" />
      </span>
      <span className={cn('truncate', !isBuilt && !isCurrent && 'opacity-70')}>{t(`pages.${page}.title`)}</span>
    </a>
  );
}

export function AppSidebar({ page }: AppSidebarProps) {
  const { t } = useTranslation();

  return (
    <aside className="flex w-76 shrink-0 flex-col gap-5 overflow-y-auto border-sidebar-border border-r bg-sidebar p-4 text-sidebar-foreground">
      <div className="flex items-center gap-3 px-1">
        <img src="/favicon.png" alt="" className="size-11 shrink-0" />
        <div className="flex min-w-0 flex-col">
          <span className="font-semibold">{t('app.title')}</span>
          <span className="truncate text-muted-foreground text-xs">{t('app.subtitle')}</span>
        </div>
      </div>
      <nav aria-label={t('app.utilities')} className="flex flex-1 flex-col gap-5">
        {SIDEBAR_GROUPS.map(({ label, isBuilt }) => (
          <div key={label} className="flex flex-col gap-0.5">
            <p className="px-2 pb-1.5 text-muted-foreground text-xs">{t(label)}</p>
            {APP_PAGES.filter((option) => PAGE_METAS[option].isBuilt === isBuilt).map((option) => (
              <SidebarLink key={option} page={option} isCurrent={option === page} />
            ))}
          </div>
        ))}
      </nav>
      <p className="px-1 font-mono text-muted-foreground text-xs">v{version}</p>
    </aside>
  );
}
