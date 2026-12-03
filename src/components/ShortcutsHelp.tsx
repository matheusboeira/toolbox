import { CircleQuestionMark } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import { Kbd, KbdGroup } from '@/components/ui/kbd.tsx';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

const MOUSE_KEYS = ['click', 'doubleClick', 'rightClick'] as const;

type MouseKey = (typeof MOUSE_KEYS)[number];

const isMouseKey = (key: string): key is MouseKey => MOUSE_KEYS.some((known) => known === key);

/**
 * `keys` are written as on the keyboard, except the mouse ones (`click`, `doubleClick`, `rightClick`).
 */
export type ShortcutGroup = { title: string; shortcuts: readonly { keys: readonly string[]; label: string }[] };

export function ShortcutsHelp({ groups }: { groups: readonly ShortcutGroup[] }) {
  const { t } = useTranslation();

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="icon"
          aria-label={t('shortcuts.title')}
          title={t('shortcuts.title')}
        >
          <CircleQuestionMark aria-hidden />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" sideOffset={8} className="w-80 gap-3 text-xs">
        {groups.map(({ title, shortcuts }) => (
          <section key={title} aria-label={title} className="flex flex-col gap-1">
            <h3 className="font-medium text-muted-foreground">{title}</h3>
            {shortcuts.map((shortcut) => (
              <div key={shortcut.label} className="flex items-center justify-between gap-3">
                <span className="truncate">{shortcut.label}</span>
                <KbdGroup className="shrink-0">
                  {shortcut.keys.map((key) => (
                    <Kbd key={key}>{isMouseKey(key) ? t(`shortcuts.mouse.${key}`) : key}</Kbd>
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
