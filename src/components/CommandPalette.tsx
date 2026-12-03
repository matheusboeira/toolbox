import { useState } from 'react';
import type { PageCommand } from '@/components/page-activity.ts';
import { QuickPicker } from '@/components/QuickPicker.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { fuzzyMatch } from '@/lib/fuzzy.ts';

export type CommandPaletteProps = { commands: readonly PageCommand[]; onClose: () => void };

/**
 * The commands of the page in front and of the app, in that order until something is typed.
 */
export function CommandPalette({ commands, onClose }: CommandPaletteProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const found = commands
    .flatMap((command, index) => {
      const match = fuzzyMatch(query, command.label);
      return match === undefined ? [] : [{ command, match, index }];
    })
    .sort((left, right) => right.match.score - left.match.score || left.index - right.index);

  return (
    <QuickPicker
      title={t('palette.title')}
      placeholder={t('palette.placeholder')}
      emptyText={t('palette.empty')}
      query={query}
      onQueryChange={setQuery}
      items={found.map(({ command, match }) => ({
        id: command.id,
        label: command.label,
        ranges: match.ranges,
        icon: command.icon,
        hint: command.hint,
      }))}
      onPick={(id) => {
        onClose();
        commands.find((command) => command.id === id)?.run();
      }}
      onClose={onClose}
    />
  );
}
