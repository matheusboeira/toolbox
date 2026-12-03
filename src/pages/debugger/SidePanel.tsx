import { cn } from 'cn';
import { ArrowDownUp, Bug, FlaskConical, type LucideIcon, SquareTerminal } from 'lucide-react';
import { useState } from 'react';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs.tsx';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isOneOf } from '@/lib/stored-value.ts';
import { ConsolePanel } from './ConsolePanel.tsx';
import { showCommandFailure } from './command-failure.ts';
import { DebugSidebar } from './DebugSidebar.tsx';
import { MocksPanel } from './MocksPanel.tsx';
import { mockRuleFrom } from './mock-rules.ts';
import { NetworkPanel } from './NetworkPanel.tsx';
import { isFailed, type NetworkRequest } from './network-requests.ts';
import { PANEL_CARD, PANEL_CONTENT, PANEL_TAB, PANEL_TABS, TAB_COUNT } from './panel-classes.ts';
import type { RuleEditing } from './scripts.ts';
import type { DebuggerState } from './useDebugger.ts';

const SIDE_TABS = ['debug', 'network', 'logs', 'mocks'] as const;

export type SidePanelProps = {
  debug: DebuggerState;
  onOpen: (sourceUrl: string, line: number) => void;
  ruleEditing: RuleEditing | undefined;
  onRuleEditingChange: (editing: RuleEditing | undefined) => void;
};

/**
 * Pausing brings the stack and variables forward, wherever the user was.
 */
export function SidePanel({ debug, onOpen, ruleEditing, onRuleEditingChange }: SidePanelProps) {
  const { t } = useTranslation();
  const [tab, setTab] = useStoredValue<SideTab>('toolbox.debugger.sideTab', 'debug', isOneOf(SIDE_TABS));
  const isPaused = debug.frames !== undefined;
  const [wasPaused, setWasPaused] = useState(isPaused);
  const [seenRuleEditing, setSeenRuleEditing] = useState(ruleEditing);
  const failedCount = [...debug.network.requests.values()].filter(isFailed).length;
  const errorCount = debug.logs.entries.filter((entry) => entry.level === 'error').length;
  const onRuleCount = debug.mocks.isMocking ? debug.mocks.rules.filter((rule) => rule.isOn).length : 0;

  if (isPaused !== wasPaused) {
    setWasPaused(isPaused);
    if (isPaused) setTab('debug');
  }
  if (ruleEditing !== seenRuleEditing) {
    setSeenRuleEditing(ruleEditing);
    if (ruleEditing !== undefined) setTab('debug');
  }

  /**
   * The rule starts from what the server answered; a body the browser no longer has leaves it empty.
   */
  function mockFrom(request: NetworkRequest) {
    debug.network
      .responseBody(request)
      .catch(() => undefined)
      .then((body) => {
        debug.mocks.edit(mockRuleFrom(crypto.randomUUID(), request, body));
        setTab('mocks');
      })
      .catch(showCommandFailure);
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
        <SideTrigger tab="mocks" count={onRuleCount} countTitle={t('debugger.mocks.onCount', { count: onRuleCount })} />
      </TabsList>
      <TabsContent value="debug" className="flex min-h-0 flex-1 flex-col">
        <DebugSidebar
          debug={debug}
          onOpen={onOpen}
          ruleEditing={ruleEditing}
          onRuleEditingChange={onRuleEditingChange}
        />
      </TabsContent>
      <TabsContent value="network" className={PANEL_CONTENT}>
        <NetworkPanel network={debug.network} mockedIds={debug.mocks.mockedIds} isPaused={isPaused} onMock={mockFrom} />
      </TabsContent>
      <TabsContent value="logs" className={PANEL_CONTENT}>
        <ConsolePanel logs={debug.logs} onOpen={onOpen} />
      </TabsContent>
      <TabsContent value="mocks" className={PANEL_CONTENT}>
        <MocksPanel mocks={debug.mocks} network={debug.network} />
      </TabsContent>
    </Tabs>
  );
}

const TAB_ICONS: Readonly<Record<SideTab, LucideIcon>> = {
  debug: Bug,
  network: ArrowDownUp,
  logs: SquareTerminal,
  mocks: FlaskConical,
};

const COUNT_COLORS: Readonly<Record<SideTab, string>> = {
  debug: 'bg-destructive',
  network: 'bg-destructive',
  logs: 'bg-destructive',
  mocks: 'bg-edited',
};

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
        <span title={countTitle} className={cn(TAB_COUNT, COUNT_COLORS[tab], 'text-background')}>
          {count}
        </span>
      )}
    </TabsTrigger>
  );
}

type SideTab = (typeof SIDE_TABS)[number];
