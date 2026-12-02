import { Moon, Sun } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { currentTheme, pickTheme } from '@/lib/theme.ts';

export function ThemeToggle() {
  const [theme, setTheme] = useState(currentTheme);
  const next = theme === 'dark' ? 'light' : 'dark';
  const Icon = theme === 'dark' ? Sun : Moon;

  function toggle() {
    pickTheme(document.documentElement, next);
    setTheme(next);
  }

  return (
    <Button type="button" variant="outline" size="icon" aria-label={`Switch to ${next} theme`} onClick={toggle}>
      <Icon aria-hidden />
    </Button>
  );
}
