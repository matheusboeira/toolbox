import { AppWindow, CircleDot, FileSearch, LocateFixed, Plug, RotateCw, TextSearch, Unplug } from 'lucide-react';
import type { Browser } from '@/api/debugger.ts';
import type { PageCommand } from '@/components/page-activity.ts';
import { t } from '@/i18n/translate.ts';
import { showCommandFailure } from './command-failure.ts';
import type { DebuggerState } from './useDebugger.ts';

export type DebuggerCommandActions = {
  onQuickOpen: () => void;
  onCodeSearch: () => void;
  onReveal: (() => void) | undefined;
};

type CommandsDebugger = Pick<
  DebuggerState,
  'status' | 'connect' | 'disconnect' | 'reloadPage' | 'areBreakpointsActive' | 'activateBreakpoints'
>;

export function debuggerCommands(
  debug: CommandsDebugger,
  browser: Browser,
  actions: DebuggerCommandActions,
): PageCommand[] {
  if (debug.status === 'connecting') return [];
  if (debug.status !== 'connected') return connectCommands(debug, browser);

  return [
    {
      id: 'quick-open',
      label: t('debugger.shortcuts.actions.quickOpen'),
      icon: FileSearch,
      hint: 'Ctrl+P',
      run: actions.onQuickOpen,
    },
    {
      id: 'code-search',
      label: t('debugger.shortcuts.actions.searchCode'),
      icon: TextSearch,
      hint: 'Ctrl+Shift+F',
      run: actions.onCodeSearch,
    },
    ...(actions.onReveal === undefined
      ? []
      : [{ id: 'reveal', label: t('debugger.tabs.reveal'), icon: LocateFixed, run: actions.onReveal }]),
    {
      id: 'breakpoints',
      label: t(
        debug.areBreakpointsActive
          ? 'debugger.commands.deactivateBreakpoints'
          : 'debugger.commands.activateBreakpoints',
      ),
      icon: CircleDot,
      hint: 'Ctrl+F8',
      run: () => debug.activateBreakpoints(!debug.areBreakpointsActive),
    },
    {
      id: 'reload',
      label: t('debugger.commands.reload'),
      icon: RotateCw,
      run: () => void debug.reloadPage().catch(showCommandFailure),
    },
    { id: 'disconnect', label: t('debugger.commands.disconnect'), icon: Unplug, run: debug.disconnect },
  ];
}

function connectCommands(debug: CommandsDebugger, browser: Browser): PageCommand[] {
  return [
    {
      id: 'connect-dedicated',
      label: t('debugger.profiles.dedicated.action'),
      icon: AppWindow,
      run: () => debug.connect(browser, 'dedicated'),
    },
    {
      id: 'connect-main',
      label: t('debugger.commands.connectMain', { browser: t(`debugger.browsers.${browser}`) }),
      icon: Plug,
      run: () => debug.connect(browser, 'main'),
    },
  ];
}
