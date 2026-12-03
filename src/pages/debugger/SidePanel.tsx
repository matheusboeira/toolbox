import { cn } from 'cn';
import { ArrowDownUp, Bug, type LucideIcon, SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ConsolePanel } from './ConsolePanel.tsx';
import { DebugSidebar } from './DebugSidebar.tsx';
import { NetworkPanel } from './NetworkPanel.tsx';
import { isFailed } from './network-requests.ts';
import { PANEL_CARD, PANEL_CONTENT, PANEL_TAB, PANEL_TABS, TAB_COUNT } from './panel-classes.ts';
import type { DebuggerState } from './useDebugger.ts';

const SIDE_TABS = ['debug', 'network', 'logs'] as const;

export type SidePanelProps = { debug: DebuggerState; onOpen: (sourceUrl: string, line: number) => void };

/**
 * Pausing brings the stack and variables forward, wherever the user was.
 */
export function SidePanel({ debug, onOpen }: SidePanelProps) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<SideTab>('debug');
  const isPaused = debug.frames !== undefined;
  const [wasPaused, setWasPaused] = useState(isPaused);
  const failedCount = [...debug.network.requests.values()].filter(isFailed).length;
  const errorCount = debug.logs.entries.filter((entry) => entry.level === 'error').length;

  if (isPaused !== wasPaused) {
    setWasPaused(isPaused);
    if (isPaused) setTab('debug');
  }

  return (
    <Tabs
      value={tab}
      onValueChange={(value) => setTab(SIDE_TABS.find((known) => known === value) ?? 'debug')}
      className={PANEL_CARD}
    >
      <TabsList variant="line" className={PANEL_TABS}>
        <SideTrigger tab="debug" />
        <SideTrigger
          tab="network"
          count={failedCount}
          countTitle={t('debugger.network.failedCount', { count: failedCount })}
        />
        <SideTrigger
          tab="logs"
          count={errorCount}
          countTitle={t('debugger.console.errorCount', { count: errorCount })}
        />
      </TabsList>
      <TabsContent value="debug" className="flex min-h-0 flex-1 flex-col">
        <DebugSidebar debug={debug} onOpen={onOpen} />
      </TabsContent>
      <TabsContent value="network" className={PANEL_CONTENT}>
        <NetworkPanel network={debug.network} isPaused={isPaused} />
      </TabsContent>
      <TabsContent value="logs" className={PANEL_CONTENT}>
        <ConsolePanel logs={debug.logs} onOpen={onOpen} />
      </TabsContent>
    </Tabs>
  );
}

const TAB_ICONS: Readonly<Record<SideTab, LucideIcon>> = { debug: Bug, network: ArrowDownUp, logs: SquareTerminal };

type SideTriggerProps = { tab: SideTab; count?: number; countTitle?: string };

function SideTrigger({ tab, count = 0, countTitle }: SideTriggerProps) {
  const { t } = useTranslation();
  const Icon = TAB_ICONS[tab];

  return (
    <TabsTrigger
      value={tab}
      title={t(`debugger.panel.${tab}`)}
      aria-label={t(`debugger.panel.${tab}`)}
      className={PANEL_TAB}
    >
      <Icon aria-hidden className="size-[18px]" />
      {count > 0 && (
        <span title={countTitle} className={cn(TAB_COUNT, 'bg-destructive text-background')}>
          {count}
        </span>
      )}
    </TabsTrigger>
  );
}

type SideTab = (typeof SIDE_TABS)[number];
