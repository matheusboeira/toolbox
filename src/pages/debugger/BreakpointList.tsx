import { Button } from '@/components/ui/button.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type BreakpointGroup, type BreakpointRow, breakpointGroups } from './breakpoint-groups.ts';
import { SidebarSection } from './SidebarSection.tsx';
import { type Breakpoint, breakpointKey, isBreakpointOn, pathOf, type Source } from './scripts.ts';

export type BreakpointListProps = {
  breakpoints: readonly Breakpoint[];
  sources: ReadonlyMap<string, Source>;
  onSwitch: (breakpoint: Breakpoint, isOn: boolean) => void;
  onRemoveAll: () => void;
  onOpen: (sourceUrl: string, line: number) => void;
};

export function BreakpointList({ breakpoints, sources, onSwitch, onRemoveAll, onOpen }: BreakpointListProps) {
  const { t } = useTranslation();
  const groups = breakpointGroups(breakpoints, sources);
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
      {groups.length === 0 && <p className="px-1 text-muted-foreground">{t('debugger.breakpoints.empty')}</p>}
      {groups.map((group) => (
        <FileBreakpoints key={group.sourceUrl} group={group} onSwitch={onSwitch} onOpen={onOpen} />
      ))}
    </SidebarSection>
  );
}

type FileBreakpointsProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen'> & { group: BreakpointGroup };

function FileBreakpoints({ group, onSwitch, onOpen }: FileBreakpointsProps) {
  return (
    <section aria-label={group.name} className="flex flex-col">
      <p title={group.folder + group.name} className="flex min-w-0 items-baseline gap-1.5 px-1 pt-1.5 pb-0.5">
        <span className="shrink-0 font-semibold">{group.name}</span>
        <span className="truncate text-muted-foreground">{group.folder}</span>
        <span className="ml-auto shrink-0 text-muted-foreground tabular-nums">{group.rows.length}</span>
      </p>
      <ul className="flex flex-col">
        {group.rows.map((row) => (
          <BreakpointItem key={breakpointKey(row.breakpoint)} row={row} onSwitch={onSwitch} onOpen={onOpen} />
        ))}
      </ul>
    </section>
  );
}

type BreakpointItemProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen'> & { row: BreakpointRow };

function BreakpointItem({ row: { breakpoint, preview }, onSwitch, onOpen }: BreakpointItemProps) {
  const { t } = useTranslation();
  const number = breakpoint.line + 1;
  const label = t('debugger.breakpoints.switch', { file: pathOf(breakpoint.sourceUrl), line: number });

  return (
    <li className="flex items-center gap-2 rounded-md pr-1 pl-3 hover:bg-accent">
      <Checkbox
        checked={isBreakpointOn(breakpoint)}
        onCheckedChange={(checked) => onSwitch(breakpoint, checked === true)}
        aria-label={label}
        title={label}
      />
      <button
        type="button"
        title={preview}
        onClick={() => onOpen(breakpoint.sourceUrl, breakpoint.line)}
        className="flex min-w-0 flex-1 justify-between gap-2 py-1 text-left font-mono"
      >
        <span className="truncate">{preview || t('debugger.breakpoints.line', { line: number })}</span>
        <span className="shrink-0 text-muted-foreground tabular-nums">{number}</span>
      </button>
    </li>
  );
}
