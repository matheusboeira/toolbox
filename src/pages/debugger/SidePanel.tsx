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
      <TabsList className="w-full">
        <TabsTrigger value="debug">{t('debugger.panel.debug')}</TabsTrigger>
        <TabsTrigger value="network">
          {t('debugger.panel.network')}
          {failedCount > 0 && (
            <span
              className="text-destructive text-xs tabular-nums"
              title={t('debugger.network.failedCount', { count: failedCount })}
            >
              {failedCount}
            </span>
          )}
        </TabsTrigger>
        <TabsTrigger value="logs">
          {t('debugger.panel.logs')}
          {errorCount > 0 && (
            <span
              className="text-destructive text-xs tabular-nums"
              title={t('debugger.console.errorCount', { count: errorCount })}
            >
              {errorCount}
            </span>
          )}
        </TabsTrigger>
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

type SideTab = (typeof SIDE_TABS)[number];
