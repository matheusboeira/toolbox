import { Button } from '@/components/ui/button.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { SidebarSection } from './SidebarSection.tsx';
import { type Breakpoint, breakpointKey, isBreakpointOn, pathOf } from './scripts.ts';

export type BreakpointListProps = {
  breakpoints: readonly Breakpoint[];
  onSwitch: (breakpoint: Breakpoint, isOn: boolean) => void;
  onRemoveAll: () => void;
  onOpen: (sourceUrl: string, line: number) => void;
};

export function BreakpointList({ breakpoints, onSwitch, onRemoveAll, onOpen }: BreakpointListProps) {
  const { t } = useTranslation();
  const sorted = breakpoints.toSorted(
    (left, right) => pathOf(left.sourceUrl).localeCompare(pathOf(right.sourceUrl)) || left.line - right.line,
  );
  const removeAll = (
    <Button type="button" variant="ghost" size="xs" disabled={breakpoints.length === 0} onClick={onRemoveAll}>
      {t('debugger.breakpoints.removeAll')}
    </Button>
  );

  return (
    <SidebarSection
      id="breakpoints"
      title={t('debugger.breakpoints.title')}
      count={breakpoints.length}
      action={removeAll}
    >
      {sorted.length === 0 && <p className="px-1 text-muted-foreground">{t('debugger.breakpoints.empty')}</p>}
      <ul className="flex flex-col">
        {sorted.map((breakpoint) => {
          const path = pathOf(breakpoint.sourceUrl);
          const label = t('debugger.breakpoints.switch', { file: path, line: breakpoint.line + 1 });

          return (
            <li key={breakpointKey(breakpoint)} className="flex items-center gap-2 rounded-md px-1 hover:bg-accent">
              <Checkbox
                checked={isBreakpointOn(breakpoint)}
                onCheckedChange={(checked) => onSwitch(breakpoint, checked === true)}
                aria-label={label}
                title={label}
              />
              <button
                type="button"
                title={path}
                onClick={() => onOpen(breakpoint.sourceUrl, breakpoint.line)}
                className="flex min-w-0 flex-1 justify-between gap-2 py-1 text-left font-mono"
              >
                <span className="truncate">{path.split('/').at(-1)}</span>
                <span className="shrink-0 text-muted-foreground tabular-nums">{breakpoint.line + 1}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </SidebarSection>
  );
}
