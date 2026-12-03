import { ChevronDown, RefreshCw, Unplug } from 'lucide-react';
import type { Browser } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { originOf } from './local-tab.ts';
import type { DebuggerState } from './useDebugger.ts';

const MENU_GAP = 8;

/**
 * A tab with no title of its own reports its address as the title, which the origin next to it already shows.
 */
function tabName(tab: { title: string; url: string }): string {
  if (tab.title !== '' && tab.title !== tab.url) return tab.title;

  const path = URL.parse(tab.url)?.pathname ?? tab.url;
  return path === '/' ? '' : path;
}

export type TargetMenuProps = { browser: Browser; debug: DebuggerState };

/**
 * Once connected, browser, tab and origin read as one target; switching tabs and disconnecting live in its menu.
 */
export function TargetMenu({ browser, debug }: TargetMenuProps) {
  const { t } = useTranslation();
  const tab = debug.tabs.find((known) => known.targetId === debug.tabId);
  const origin = tab === undefined ? undefined : originOf(tab.url)?.replace(/^https?:\/\//, '');
  const name = tab === undefined ? t('debugger.pickTab') : tabName(tab);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button type="button" variant="outline" className="max-w-[28rem]" title={tab?.url}>
          <span aria-hidden className="size-2 shrink-0 rounded-full bg-running" />
          <span className="shrink-0">{t(`debugger.browsers.${browser}`)}</span>
          {name !== '' && <span className="truncate">· {name}</span>}
          {origin !== undefined && <span className="shrink-0 text-muted-foreground">{origin}</span>}
          <ChevronDown aria-hidden className="shrink-0 text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" sideOffset={MENU_GAP} className="w-96">
        <DropdownMenuLabel>{t('debugger.tab')}</DropdownMenuLabel>
        <DropdownMenuRadioGroup value={debug.tabId ?? ''} onValueChange={debug.attach}>
          {debug.tabs.map((known) => (
            <DropdownMenuRadioItem key={known.targetId} value={known.targetId} title={known.url}>
              <span className="truncate">{known.title || known.url}</span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={debug.refreshTabs}>
          <RefreshCw aria-hidden />
          {t('debugger.refreshTabs')}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={debug.disconnect}>
          <Unplug aria-hidden />
          {t('debugger.disconnect')}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
