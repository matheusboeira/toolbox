import { ArrowDownUp, Bug, type LucideIcon, SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ConsolePanel } from './ConsolePanel.tsx';
import { DebugSidebar } from './DebugSidebar.tsx';
import { NetworkPanel } from './NetworkPanel.tsx';
import { isFailed } from './network-requests.ts';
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
      className="flex min-h-0 flex-col gap-2"
    >
      <TabsList variant="line" className="w-full justify-start border-b px-1">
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
      <TabsContent value="debug" className="flex min-h-0 flex-col">
        <DebugSidebar debug={debug} onOpen={onOpen} />
      </TabsContent>
      <TabsContent value="network" className="flex min-h-0 flex-col gap-2 rounded-xl border bg-card p-2 text-xs">
        <NetworkPanel network={debug.network} isPaused={isPaused} />
      </TabsContent>
      <TabsContent value="logs" className="flex min-h-0 flex-col gap-2 rounded-xl border bg-card p-2 text-xs">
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
      className="relative h-8 flex-none px-2.5"
    >
      <Icon aria-hidden className="size-[18px]" />
      {count > 0 && (
        <span
          title={countTitle}
          className="absolute top-0 right-0 min-w-4 rounded-full bg-destructive px-1 text-[0.65rem] text-background tabular-nums leading-4"
        >
          {count}
        </span>
      )}
    </TabsTrigger>
  );
}

type SideTab = (typeof SIDE_TABS)[number];
