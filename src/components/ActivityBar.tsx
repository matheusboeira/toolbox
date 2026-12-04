import { cn } from 'cn';
import { ArrowLeftRight, FilePen, Files, type LucideIcon, Search } from 'lucide-react';
import { type ReactElement, useEffect, useState } from 'react';
import { SIDE_PANELS, type SidePanel, useSidePanel } from '@/components/side-panel.ts';
import { ThemeToggle } from '@/components/ThemeToggle.tsx';
import { ToolPicker } from '@/components/ToolPicker.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type AppPage, PAGE_ICONS, shortcutPage } from '@/lib/app-pages.ts';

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

type PickerButtonProps = { page: AppPage; isLive: boolean; onOpen: () => void };

/**
 * The current tool's icon, with a corner that says it swaps tools.
 */
function PickerButton({ page, isLive, onOpen }: PickerButtonProps) {
  const { t } = useTranslation();
  const Icon = PAGE_ICONS[page];
  const title = t(`pages.${page}.title`);
  const label = t('app.picker.change', { tool: isLive ? `${title} · ${t('app.live')}` : title });

  return (
    <ActivityTooltip label={label}>
      <button
        type="button"
        aria-haspopup="dialog"
        aria-label={label}
        onClick={onOpen}
        className={cn(
          ACTIVITY_ITEM,
          'border border-primary/40 bg-primary/10 text-primary-ink hover:bg-primary/20 hover:text-primary-ink',
        )}
      >
        <Icon aria-hidden />
        {isLive && (
          <span aria-hidden className="absolute top-1 right-1 size-2 rounded-full bg-running ring-2 ring-sidebar" />
        )}
        <span
          aria-hidden
          className="absolute right-0.5 bottom-0.5 grid size-3 place-items-center rounded-sm bg-sidebar text-muted-foreground"
        >
          <ArrowLeftRight strokeWidth={2.5} className="size-2.5!" />
        </span>
      </button>
    </ActivityTooltip>
  );
}

/**
 * Ctrl and a digit swap tools from anywhere, as the picker's cards say.
 */
function usePageShortcuts() {
  useEffect(() => {
    function openOnShortcut(event: KeyboardEvent) {
      const page = shortcutPage(event);
      if (page === undefined) return;

      event.preventDefault();
      window.location.hash = page;
    }

    window.addEventListener('keydown', openOnShortcut);

    return () => window.removeEventListener('keydown', openOnShortcut);
  }, []);
}

export type ActivityBarProps = { page: AppPage; livePages: ReadonlySet<AppPage> };

/**
 * The tool picker first, then the panels of the tool in front, as VS Code's activity bar shows a view's panels.
 * The debugger's panels list the page's files, so they wait for a browser to connect.
 */
export function ActivityBar({ page, livePages }: ActivityBarProps) {
  const { t } = useTranslation();
  const sidePanel = useSidePanel();
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const isConnected = livePages.has('debugger');

  usePageShortcuts();

  function pick(picked: AppPage) {
    setIsPickerOpen(false);
    window.location.hash = picked;
  }

  return (
    <aside className="flex w-12 shrink-0 flex-col items-center gap-1 border-sidebar-border border-r bg-sidebar py-2 text-sidebar-foreground">
      <PickerButton page={page} isLive={livePages.has(page)} onOpen={() => setIsPickerOpen(true)} />
      {page === 'debugger' && (
        <>
          <Separator className="my-1 data-horizontal:w-6" />
          <nav aria-label={t('app.panels.label')} className="flex flex-col items-center gap-1">
            {SIDE_PANELS.map((panel) => (
              <PanelButton
                key={panel}
                panel={panel}
                isCurrent={sidePanel.panel === panel}
                isDisabled={!isConnected}
                onPick={() => sidePanel.toggle(panel)}
              />
            ))}
          </nav>
        </>
      )}
      <ThemeToggle className={cn(ACTIVITY_ITEM, 'mt-auto')} />
      {isPickerOpen && (
        <ToolPicker page={page} livePages={livePages} onPick={pick} onClose={() => setIsPickerOpen(false)} />
      )}
    </aside>
  );
}
