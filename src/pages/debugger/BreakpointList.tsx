import { cn } from 'cn';
import { CircleOff, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuTrigger } from '@/components/ui/context-menu.tsx';
import { Input } from '@/components/ui/input.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type BreakpointGroup, type BreakpointRow, breakpointGroups } from './breakpoint-groups.ts';
import { ConfirmAction, HeaderTip } from './ConfirmAction.tsx';
import { SidebarSection } from './SidebarSection.tsx';
import {
  BREAKPOINT_RULES,
  type Breakpoint,
  type BreakpointRule,
  breakpointKey,
  isBreakpointOn,
  pathOf,
  type RuleEditing,
  ruleOf,
  type Source,
} from './scripts.ts';

export type BreakpointListProps = {
  breakpoints: readonly Breakpoint[];
  sources: ReadonlyMap<string, Source>;
  onSwitch: (breakpoint: Breakpoint, isOn: boolean) => void;
  onRemoveAll: () => void;
  areActive: boolean;
  onActivate: (isActive: boolean) => void;
  onOpen: (sourceUrl: string, line: number) => void;
  rules: RuleActions;
};

export type RuleActions = {
  editing: RuleEditing | undefined;
  onEditingChange: (editing: RuleEditing | undefined) => void;
  onSet: (breakpoint: Breakpoint, rule: BreakpointRule, text: string) => void;
};

export function BreakpointList({
  breakpoints,
  sources,
  onSwitch,
  onRemoveAll,
  areActive,
  onActivate,
  onOpen,
  rules,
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
      <ConfirmAction
        label={t('debugger.breakpoints.removeAll')}
        confirmLabel={t('debugger.breakpoints.confirmRemoveAll')}
        cancelLabel={t('debugger.breakpoints.cancelRemoveAll')}
        icon={<Trash2 aria-hidden className="size-3.5" />}
        isDisabled={breakpoints.length === 0}
        onConfirm={onRemoveAll}
      />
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
          <FileBreakpoints group={group} areActive={areActive} onSwitch={onSwitch} onOpen={onOpen} rules={rules} />
        </div>
      ))}
    </SidebarSection>
  );
}

type FileBreakpointsProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen' | 'areActive' | 'rules'> & {
  group: BreakpointGroup;
};

function FileBreakpoints({ group, areActive, onSwitch, onOpen, rules }: FileBreakpointsProps) {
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
            rules={rules}
          />
        ))}
      </ul>
    </section>
  );
}

type BreakpointItemProps = Pick<BreakpointListProps, 'onSwitch' | 'onOpen' | 'areActive' | 'rules'> & {
  row: BreakpointRow;
};

/**
 * While every breakpoint is deactivated, the boxes show none of them on and wait, keeping each one's own choice.
 */
function BreakpointItem({ row: { breakpoint, preview }, areActive, onSwitch, onOpen, rules }: BreakpointItemProps) {
  const { t } = useTranslation();
  const number = breakpoint.line + 1;
  const label = t('debugger.breakpoints.switch', { file: pathOf(breakpoint.sourceUrl), line: number });
  const key = breakpointKey(breakpoint);
  const rule = ruleOf(breakpoint);
  const editedRule = rules.editing?.key === key ? rules.editing.rule : undefined;

  return (
    <li className="flex flex-col">
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div className="flex items-center gap-2 rounded-md pr-1 pl-3 hover:bg-accent">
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
          </div>
        </ContextMenuTrigger>
        <RuleMenu
          hasRule={rule !== undefined}
          onEdit={(edited) => rules.onEditingChange({ key, rule: edited })}
          onClear={() => rule !== undefined && rules.onSet(breakpoint, rule, '')}
        />
      </ContextMenu>
      {editedRule === undefined ? (
        rule !== undefined && (
          <button
            type="button"
            onClick={() => rules.onEditingChange({ key, rule })}
            className="truncate pb-1 pl-9 text-left font-mono text-muted-foreground hover:text-foreground"
          >
            {t(`debugger.breakpoints.rules.${rule}.shown`, { text: breakpoint[rule] ?? '' })}
          </button>
        )
      ) : (
        <RuleField
          rule={editedRule}
          initialText={breakpoint[editedRule] ?? ''}
          onSubmit={(text) => {
            rules.onSet(breakpoint, editedRule, text);
            rules.onEditingChange(undefined);
          }}
          onCancel={() => rules.onEditingChange(undefined)}
        />
      )}
    </li>
  );
}

type RuleMenuProps = { hasRule: boolean; onEdit: (rule: BreakpointRule) => void; onClear: () => void };

function RuleMenu({ hasRule, onEdit, onClear }: RuleMenuProps) {
  const { t } = useTranslation();

  return (
    <ContextMenuContent>
      {BREAKPOINT_RULES.map((rule) => (
        <ContextMenuItem key={rule} onSelect={() => onEdit(rule)}>
          {t(`debugger.breakpoints.rules.${rule}.action`)}
        </ContextMenuItem>
      ))}
      <ContextMenuItem disabled={!hasRule} onSelect={onClear}>
        {t('debugger.breakpoints.rules.clear')}
      </ContextMenuItem>
    </ContextMenuContent>
  );
}

type RuleFieldProps = {
  rule: BreakpointRule;
  initialText: string;
  onSubmit: (text: string) => void;
  onCancel: () => void;
};

/**
 * Enter or leaving the field keeps the text; Escape drops it.
 */
function RuleField({ rule, initialText, onSubmit, onCancel }: RuleFieldProps) {
  const { t } = useTranslation();
  const [text, setText] = useState(initialText);

  return (
    <Input
      autoFocus
      value={text}
      onChange={(event) => setText(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === 'Enter') onSubmit(text);
        if (event.key === 'Escape') onCancel();
      }}
      onBlur={() => onSubmit(text)}
      placeholder={t(`debugger.breakpoints.rules.${rule}.placeholder`)}
      aria-label={t(`debugger.breakpoints.rules.${rule}.action`)}
      className="my-1 ml-9 h-7 w-auto font-mono text-xs md:text-xs"
    />
  );
}
