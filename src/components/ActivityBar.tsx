import { cn } from 'cn';
import { FilePen, Files, type LucideIcon, Search } from 'lucide-react';
import type { ReactElement } from 'react';
import { SIDE_PANELS, type SidePanel, useSidePanel } from '@/components/side-panel.ts';
import { ThemeToggle } from '@/components/ThemeToggle.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, PAGE_ICONS } from '@/lib/app-pages.ts';

const PANEL_ICONS: Readonly<Record<SidePanel, LucideIcon>> = { files: Files, search: Search, edited: FilePen };

const COUNT_COLORS: Readonly<Record<SidePanel, string>> = {
  files: 'bg-muted text-foreground',
  search: 'bg-primary text-primary-foreground',
  edited: 'bg-edited text-background',
};

/**
 * One size for every item of the bar, so icons, links and the theme toggle line up.
 */
export const ACTIVITY_ITEM =
  'relative flex size-10 items-center justify-center rounded-lg text-muted-foreground transition-colors hover:bg-sidebar-accent hover:text-sidebar-foreground disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-5';

/**
 * The bar on the item's left edge, as VS Code marks the open panel.
 */
const CURRENT_ITEM =
  'text-sidebar-foreground before:absolute before:inset-y-2 before:-left-1 before:w-0.5 before:rounded-full before:bg-primary-ink';

/**
 * The trigger is a span, so a disabled button still shows why.
 */
function ActivityTooltip({ label, children }: { label: string; children: ReactElement }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="flex">{children}</span>
      </TooltipTrigger>
      <TooltipContent side="right" sideOffset={8}>
        {label}
      </TooltipContent>
    </Tooltip>
  );
}

type PanelButtonProps = { panel: SidePanel; isCurrent: boolean; isDisabled: boolean; onPick: () => void };

function PanelButton({ panel, isCurrent, isDisabled, onPick }: PanelButtonProps) {
  const { t } = useTranslation();
  const count = useSidePanel().counts[panel];
  const Icon = PANEL_ICONS[panel];
  const label = t(`app.panels.${panel}`);

  return (
    <ActivityTooltip label={isDisabled ? t('app.panels.needsConnection') : label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={isCurrent}
        disabled={isDisabled}
        onClick={onPick}
        className={cn(ACTIVITY_ITEM, isCurrent && !isDisabled && CURRENT_ITEM)}
      >
        <Icon aria-hidden />
        {count !== undefined && (
          <span
            className={cn(
              'absolute right-0.5 bottom-0.5 min-w-4 rounded-full px-1 text-center font-medium text-[0.65rem] leading-4 tabular-nums',
              COUNT_COLORS[panel],
            )}
          >
            {count}
          </span>
        )}
      </button>
    </ActivityTooltip>
  );
}

function PageLink({ page, isCurrent, isLive }: { page: AppPage; isCurrent: boolean; isLive: boolean }) {
  const { t } = useTranslation();
  const Icon = PAGE_ICONS[page];
  const title = t(`pages.${page}.title`);
  const label = isLive ? `${title} · ${t('app.live')}` : title;

  return (
    <ActivityTooltip label={label}>
      <a
        href={`#${page}`}
        aria-label={label}
        aria-current={isCurrent ? 'page' : undefined}
        className={cn(ACTIVITY_ITEM, isCurrent && CURRENT_ITEM)}
      >
        <Icon aria-hidden />
        {isLive && (
          <span aria-hidden className="absolute right-2 bottom-2 size-2 rounded-full bg-running ring-2 ring-sidebar" />
        )}
      </a>
    </ActivityTooltip>
  );
}

export type ActivityBarProps = { page: AppPage; livePages: ReadonlySet<AppPage> };

/**
 * The panels beside the code on top, the pages below, as in VS Code's activity bar. The files and edited panels need
 * the debugger connected, since they list the page's files; the search covers the system folders without it.
 */
export function ActivityBar({ page, livePages }: ActivityBarProps) {
  const { t } = useTranslation();
  const sidePanel = useSidePanel();
  const isDebuggerShown = page === 'debugger';

  function pick(panel: SidePanel) {
    if (isDebuggerShown) {
      sidePanel.toggle(panel);
      return;
    }
    sidePanel.show(panel);
    window.location.hash = 'debugger';
  }

  return (
    <aside className="flex w-12 shrink-0 flex-col items-center gap-1 border-sidebar-border border-r bg-sidebar py-2 text-sidebar-foreground">
      <img src="/favicon.png" alt={t('app.title')} className="mb-2 size-8" />
      <nav aria-label={t('app.panels.label')} className="flex flex-col items-center gap-1">
        {SIDE_PANELS.map((panel) => (
          <PanelButton
            key={panel}
            panel={panel}
            isCurrent={isDebuggerShown && sidePanel.panel === panel}
            isDisabled={panel !== 'search' && !livePages.has('debugger')}
            onPick={() => pick(panel)}
          />
        ))}
      </nav>
      <nav aria-label={t('app.utilities')} className="mt-auto flex flex-col items-center gap-1">
        {APP_PAGES.map((option) => (
          <PageLink key={option} page={option} isCurrent={option === page} isLive={livePages.has(option)} />
        ))}
      </nav>
      <Separator className="my-1 data-horizontal:w-6" />
      <ThemeToggle className={ACTIVITY_ITEM} />
    </aside>
  );
}
