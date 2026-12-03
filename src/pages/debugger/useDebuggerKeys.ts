import { useEffect } from 'react';
import { useIsPageActive } from '@/components/page-activity.ts';
import type { STEPS } from './useDebugger.ts';

/**
 * F5 and F11 would otherwise reload the Toolbox window and toggle full screen.
 */
const STEP_KEYS: Readonly<Record<string, (typeof STEPS)[number]>> = {
  F5: 'resume',
  F10: 'stepOver',
  F11: 'stepInto',
  'Shift+F11': 'stepOut',
};

const isCodeSearchKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && event.shiftKey && event.key.toLowerCase() === 'f';

const isQuickOpenKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'p';

const isBackKey = (event: KeyboardEvent): boolean => event.altKey && event.key === 'ArrowLeft';

const isForwardKey = (event: KeyboardEvent): boolean => event.altKey && event.key === 'ArrowRight';

const isActivateBreakpointsKey = (event: KeyboardEvent): boolean => event.ctrlKey && event.key === 'F8';

const isCloseTabKey = (event: KeyboardEvent): boolean => event.ctrlKey && event.key.toLowerCase() === 'w';

export type DebuggerShortcuts = {
  onCodeSearch: () => void;
  onQuickOpen: () => void;
  onBack: () => void;
  onForward: () => void;
  onCloseTab: () => void;
  onActivateBreakpoints: () => void;
};

export function useDebuggerKeys(step: (kind: (typeof STEPS)[number]) => void, handlers: DebuggerShortcuts) {
  const isActive = useIsPageActive();

  useEffect(() => {
    if (!isActive) return;

    const shortcuts: [(event: KeyboardEvent) => boolean, () => void][] = [
      [isBackKey, handlers.onBack],
      [isForwardKey, handlers.onForward],
      [isCloseTabKey, handlers.onCloseTab],
      [isCodeSearchKey, handlers.onCodeSearch],
      [isQuickOpenKey, handlers.onQuickOpen],
      [isActivateBreakpointsKey, handlers.onActivateBreakpoints],
    ];

    function handleKey(event: KeyboardEvent) {
      const kind = STEP_KEYS[event.shiftKey ? `Shift+${event.key}` : event.key];
      const action =
        shortcuts.find(([matches]) => matches(event))?.[1] ?? (kind === undefined ? undefined : () => step(kind));
      if (action === undefined) return;

      event.preventDefault();
      action();
    }

    window.addEventListener('keydown', handleKey);

    return () => window.removeEventListener('keydown', handleKey);
  }, [isActive, step, handlers]);
}
