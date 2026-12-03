import { SunMoon } from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import type { PageCommand } from '@/components/page-activity.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, PAGE_ICONS } from '@/lib/app-pages.ts';
import { pickTheme, shownTheme } from '@/lib/theme.ts';

const isPaletteKey = (event: KeyboardEvent): boolean => event.ctrlKey && event.key.toLowerCase() === 'k';

/**
 * Ctrl+K opens the palette on any page. It takes a snapshot of the commands then, so pages hand theirs over freely.
 */
export function useCommandPalette(page: AppPage) {
  const { t } = useTranslation();
  const pageCommands = useRef<Partial<Record<AppPage, readonly PageCommand[]>>>({});
  const [shown, setShown] = useState<readonly PageCommand[]>();

  function appCommands(): PageCommand[] {
    const pages = APP_PAGES.filter((option) => option !== page).map((option) => ({
      id: `page-${option}`,
      label: t('palette.goTo', { page: t(`pages.${option}.title`) }),
      icon: PAGE_ICONS[option],
      run: () => {
        window.location.hash = option;
      },
    }));
    const next = shownTheme() === 'dark' ? 'light' : 'dark';
    const theme = {
      id: 'theme',
      label: t(`app.theme.${next}`),
      icon: SunMoon,
      run: () => pickTheme(document.documentElement, next),
    };

    return [...pages, theme];
  }

  const open = useEffectEvent(() => setShown([...(pageCommands.current[page] ?? []), ...appCommands()]));

  useEffect(() => {
    function toggleOnShortcut(event: KeyboardEvent) {
      if (!isPaletteKey(event)) return;

      event.preventDefault();
      open();
    }

    window.addEventListener('keydown', toggleOnShortcut);

    return () => window.removeEventListener('keydown', toggleOnShortcut);
  }, []);

  return {
    shown,
    close: () => setShown(undefined),
    commandsChanged: (commandsPage: AppPage, commands: readonly PageCommand[]) => {
      pageCommands.current[commandsPage] = commands;
    },
  };
}
