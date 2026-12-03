import { ShortcutsHelp } from '@/components/ShortcutsHelp.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

const SHORTCUT_GROUPS = [
  {
    group: 'run',
    shortcuts: [
      { keys: ['F5'], action: 'resume' },
      { keys: ['F10'], action: 'stepOver' },
      { keys: ['F11'], action: 'stepInto' },
      { keys: ['Shift', 'F11'], action: 'stepOut' },
      { keys: ['Shift', 'click'], action: 'switchBreakpoint' },
      { keys: ['Ctrl', 'F8'], action: 'activateBreakpoints' },
    ],
  },
  {
    group: 'navigate',
    shortcuts: [
      { keys: ['Ctrl', 'K'], action: 'palette' },
      { keys: ['Ctrl', 'P'], action: 'quickOpen' },
      { keys: ['Ctrl', 'F'], action: 'filterFiles' },
      { keys: ['Ctrl', 'Shift', 'F'], action: 'searchCode' },
      { keys: ['Ctrl', 'click'], action: 'goToDefinition' },
      { keys: ['Ctrl', 'click'], action: 'openInNewTab' },
      { keys: ['Alt', '←'], action: 'back' },
      { keys: ['Alt', '→'], action: 'forward' },
      { keys: ['doubleClick'], action: 'pinTab' },
      { keys: ['Ctrl', 'W'], action: 'closeTab' },
    ],
  },
  {
    group: 'edit',
    shortcuts: [
      { keys: ['rightClick'], action: 'lineMenu' },
      { keys: ['Ctrl', 'Enter'], action: 'applyEdit' },
      { keys: ['Esc'], action: 'cancelEdit' },
    ],
  },
  {
    group: 'network',
    shortcuts: [{ keys: ['↑', '↓'], action: 'neighborRequest' }],
  },
] as const;

export function DebuggerShortcuts() {
  const { t } = useTranslation();
  const groups = SHORTCUT_GROUPS.map(({ group, shortcuts }) => ({
    title: t(`debugger.shortcuts.groups.${group}`),
    shortcuts: shortcuts.map(({ keys, action }) => ({ keys, label: t(`debugger.shortcuts.actions.${action}`) })),
  }));

  return <ShortcutsHelp groups={groups} />;
}
