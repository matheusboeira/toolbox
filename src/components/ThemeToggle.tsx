import { Moon, Sun } from 'lucide-react';
import { useSyncExternalStore } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { pickTheme, shownTheme, subscribeToShownTheme } from '@/lib/theme.ts';

export function ThemeToggle() {
  const { t } = useTranslation();
  const theme = useSyncExternalStore(subscribeToShownTheme, shownTheme);
  const next = theme === 'dark' ? 'light' : 'dark';
  const Icon = theme === 'dark' ? Sun : Moon;

  function toggle() {
    pickTheme(document.documentElement, next);
  }

  const label = t(`app.theme.${next}`);

  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      title={label}
      className="text-muted-foreground"
      onClick={toggle}
    >
      <Icon aria-hidden />
    </Button>
  );
}
