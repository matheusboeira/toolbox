import { cn } from 'cn';
import { Check, CircleOff, Trash2, X } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type BreakpointGroup, type BreakpointRow, breakpointGroups } from './breakpoint-groups.ts';
import { SidebarSection } from './SidebarSection.tsx';
import { type Breakpoint, breakpointKey, isBreakpointOn, pathOf, type Source } from './scripts.ts';

export type BreakpointListProps = {
  breakpoints: readonly Breakpoint[];
  sources: ReadonlyMap<string, Source>;
  onSwitch: (breakpoint: Breakpoint, isOn: boolean) => void;
  onRemoveAll: () => void;
  areActive: boolean;
  onActivate: (isActive: boolean) => void;
  onOpen: (sourceUrl: string, line: number) => void;
};

export function BreakpointList({
  breakpoints,
  sources,
  onSwitch,
  onRemoveAll,
  areActive,
  onActivate,
  onOpen,
}: BreakpointListProps) {
  const { t } = useTranslation();
  const groups = breakpointGroups(breakpoints, sources);
  const activeLabel = t(areActive ? 'debugger.breakpoints.deactivate' : 'debugger.breakpoints.activate');
  const actions = (
    <>
      <HeaderTip label={activeLabel}>
        <Toggle
          pressed={!areActive}
          onPressedChange={(isPressed) => onActivate(!isPressed)}
          aria-label={activeLabel}
          className="size-7 min-w-7 rounded-[min(var(--radius-md),12px)] px-0"
        >
          <CircleOff aria-hidden className="size-3.5" />
        </Toggle>
      </HeaderTip>
      <RemoveAll count={breakpoints.length} onRemoveAll={onRemoveAll} />
    </>
  );

  return (
    <SidebarSection
      id="breakpoints"
      title={t('debugger.breakpoints.title')}
      count={breakpoints.length}
      action={actions}
    >
      {groups.length === 0 && <p className="px-1 text-muted-foreground">{t('debugger.breakpoints.empty')}</p>}
      {groups.map((group) => (
        <div key={group.sourceUrl} className={cn(!areActive && 'text-muted-foreground')}>
          <FileBreakpoints group={group} areActive={areActive} onSwitch={onSwitch} onOpen={onOpen} />
        </div>
      ))}
    </SidebarSection>
  );
}

type FileBreakpointsProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen' | 'areActive'> & { group: BreakpointGroup };

function FileBreakpoints({ group, areActive, onSwitch, onOpen }: FileBreakpointsProps) {
  return (
    <section aria-label={group.name} className="flex flex-col">
      <p title={group.folder + group.name} className="flex min-w-0 items-baseline gap-1.5 px-1 pt-1.5 pb-0.5">
        <span className="shrink-0 font-semibold">{group.name}</span>
        <span className="truncate text-muted-foreground">{group.folder}</span>
        <span className="ml-auto shrink-0 text-muted-foreground tabular-nums">{group.rows.length}</span>
      </p>
      <ul className="flex flex-col">
        {group.rows.map((row) => (
          <BreakpointItem
            key={breakpointKey(row.breakpoint)}
            row={row}
            areActive={areActive}
            onSwitch={onSwitch}
            onOpen={onOpen}
          />
        ))}
      </ul>
    </section>
  );
}

type BreakpointItemProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen' | 'areActive'> & { row: BreakpointRow };

/**
 * While every breakpoint is deactivated, the boxes show none of them on and wait, keeping each one's own choice.
 */
function BreakpointItem({ row: { breakpoint, preview }, areActive, onSwitch, onOpen }: BreakpointItemProps) {
  const { t } = useTranslation();
  const number = breakpoint.line + 1;
  const label = t('debugger.breakpoints.switch', { file: pathOf(breakpoint.sourceUrl), line: number });

  return (
    <li className="flex items-center gap-2 rounded-md pr-1 pl-3 hover:bg-accent">
      <Checkbox
        checked={areActive && isBreakpointOn(breakpoint)}
        disabled={!areActive}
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

const TOOLTIP_GAP = 8;

/**
 * The span keeps the tip on a disabled button, which gets no pointer events of its own.
 */
function HeaderTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{children}</span>
      </TooltipTrigger>
      <TooltipContent side="bottom" sideOffset={TOOLTIP_GAP}>
        {label}
      </TooltipContent>
    </Tooltip>
  );
}

/**
 * Removing every breakpoint cannot be undone, so the trash asks once more in place: check removes, X keeps them.
 */
function RemoveAll({ count, onRemoveAll }: { count: number; onRemoveAll: () => void }) {
  const { t } = useTranslation();
  const [isConfirming, setIsConfirming] = useState(false);

  if (isConfirming && count === 0) setIsConfirming(false);

  if (!isConfirming) {
    return (
      <HeaderTip label={t('debugger.breakpoints.removeAll')}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('debugger.breakpoints.removeAll')}
          disabled={count === 0}
          onClick={() => setIsConfirming(true)}
        >
          <Trash2 aria-hidden className="size-3.5" />
        </Button>
      </HeaderTip>
    );
  }

  return (
    <>
      <HeaderTip label={t('debugger.breakpoints.confirmRemoveAll')}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('debugger.breakpoints.confirmRemoveAll')}
          onClick={() => {
            setIsConfirming(false);
            onRemoveAll();
          }}
          className="text-destructive hover:bg-destructive/10 hover:text-destructive"
        >
          <Check aria-hidden className="size-3.5" />
        </Button>
      </HeaderTip>
      <HeaderTip label={t('debugger.breakpoints.cancelRemoveAll')}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('debugger.breakpoints.cancelRemoveAll')}
          onClick={() => setIsConfirming(false)}
        >
          <X aria-hidden className="size-3.5" />
        </Button>
      </HeaderTip>
    </>
  );
}
