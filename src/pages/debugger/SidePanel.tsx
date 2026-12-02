import { useState } from 'react';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { DebugSidebar } from './DebugSidebar.tsx';
import { NetworkPanel } from './NetworkPanel.tsx';
import type { DebuggerState } from './useDebugger.ts';

const SIDE_TABS = ['debug', 'network'] as const;

export type SidePanelProps = { debug: DebuggerState; onOpen: (sourceUrl: string, line: number) => void };

/**
 * Pausing brings the stack and variables forward, wherever the user was.
 */
export function SidePanel({ debug, onOpen }: SidePanelProps) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<SideTab>('debug');
  const isPaused = debug.frames !== undefined;
  const [wasPaused, setWasPaused] = useState(isPaused);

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
          <span className="text-muted-foreground text-xs tabular-nums">{debug.network.requests.size}</span>
        </TabsTrigger>
      </TabsList>
      <TabsContent value="debug" className="flex min-h-0 flex-col">
        <DebugSidebar debug={debug} onOpen={onOpen} />
      </TabsContent>
      <TabsContent value="network" className="flex min-h-0 flex-col gap-2 rounded-xl border bg-card p-2 text-xs">
        <NetworkPanel network={debug.network} isPaused={isPaused} />
      </TabsContent>
    </Tabs>
  );
}

type SideTab = (typeof SIDE_TABS)[number];
