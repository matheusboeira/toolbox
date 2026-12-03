import { Moon, Sun } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { currentTheme, pickTheme } from '@/lib/theme.ts';

export function ThemeToggle() {
  const { t } = useTranslation();
  const [theme, setTheme] = useState(currentTheme);
  const next = theme === 'dark' ? 'light' : 'dark';
  const Icon = theme === 'dark' ? Sun : Moon;

  function toggle() {
    pickTheme(document.documentElement, next);
    setTheme(next);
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
