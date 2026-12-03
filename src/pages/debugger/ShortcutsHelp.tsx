import { CircleQuestionMark } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import { Kbd, KbdGroup } from '@/components/ui/kbd.tsx';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

const MOUSE_KEYS = ['click', 'doubleClick', 'rightClick'] as const;

type MouseKey = (typeof MOUSE_KEYS)[number];

type Shortcut = { keys: readonly string[]; action: ShortcutAction };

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
      { keys: ['Ctrl', 'F'], action: 'filterFiles' },
      { keys: ['Ctrl', 'Shift', 'F'], action: 'searchCode' },
      { keys: ['Ctrl', 'click'], action: 'goToDefinition' },
      { keys: ['Alt', '←'], action: 'back' },
      { keys: ['Alt', '→'], action: 'forward' },
      { keys: ['doubleClick'], action: 'pinTab' },
      { keys: ['Ctrl', 'W'], action: 'closeTab' },
    ],
  },
  {
    group: 'edit',
    shortcuts: [
      { keys: ['doubleClick'], action: 'editLine' },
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

const isMouseKey = (key: string): key is MouseKey => MOUSE_KEYS.some((known) => known === key);

export function ShortcutsHelp() {
  const { t } = useTranslation();

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="icon"
          aria-label={t('debugger.shortcuts.title')}
          title={t('debugger.shortcuts.title')}
        >
          <CircleQuestionMark aria-hidden />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" sideOffset={8} className="w-80 gap-3 text-xs">
        {SHORTCUT_GROUPS.map(({ group, shortcuts }) => (
          <section key={group} aria-label={t(`debugger.shortcuts.groups.${group}`)} className="flex flex-col gap-1">
            <h3 className="font-medium text-muted-foreground">{t(`debugger.shortcuts.groups.${group}`)}</h3>
            {shortcuts.map((shortcut: Shortcut) => (
              <div key={shortcut.action} className="flex items-center justify-between gap-3">
                <span className="truncate">{t(`debugger.shortcuts.actions.${shortcut.action}`)}</span>
                <KbdGroup className="shrink-0">
                  {shortcut.keys.map((key) => (
                    <Kbd key={key}>{isMouseKey(key) ? t(`debugger.shortcuts.mouse.${key}`) : key}</Kbd>
                  ))}
                </KbdGroup>
              </div>
            ))}
          </section>
        ))}
      </PopoverContent>
    </Popover>
  );
}

type ShortcutAction = (typeof SHORTCUT_GROUPS)[number]['shortcuts'][number]['action'];
