import { Search } from 'lucide-react';
import { SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import type { PageCommand } from '@/components/page-activity.ts';
import { t } from '@/i18n/translate.ts';
import { MODE_ICONS } from './mode-icons.ts';

export type SearchCommandActions = { onFocus: () => void; onModeChange: (mode: SearchMode) => void };

export function searchCommands(mode: SearchMode, actions: SearchCommandActions): PageCommand[] {
  const modes = SEARCH_MODES.filter((option) => option !== mode).map((option) => ({
    id: `mode-${option}`,
    label: t('search.commands.mode', { mode: t(`search.modes.${option}`).toLowerCase() }),
    icon: MODE_ICONS[option],
    run: () => actions.onModeChange(option),
  }));

  return [
    { id: 'focus', label: t('search.shortcuts.actions.focus'), icon: Search, hint: 'Ctrl+L', run: actions.onFocus },
    ...modes,
  ];
}
