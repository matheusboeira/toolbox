import { useEffect } from 'react';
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

export function useDebuggerKeys(step: (kind: (typeof STEPS)[number]) => void, onCodeSearch: () => void) {
  useEffect(() => {
    function handleKey(event: KeyboardEvent) {
      const kind = STEP_KEYS[event.shiftKey ? `Shift+${event.key}` : event.key];

      if (isCodeSearchKey(event)) {
        event.preventDefault();
        onCodeSearch();
        return;
      }

      if (kind === undefined) return;

      event.preventDefault();
      step(kind);
    }

    window.addEventListener('keydown', handleKey);

    return () => window.removeEventListener('keydown', handleKey);
  }, [step, onCodeSearch]);
}
