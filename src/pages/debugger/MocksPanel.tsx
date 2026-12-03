import { cn } from 'cn';
import { Globe, GripVertical, Pause, Plus } from 'lucide-react';
import { type KeyboardEvent, type PointerEvent, useState } from 'react';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Switch } from '@/components/ui/switch.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes } from '@/lib/format.ts';
import { MockEditor } from './MockEditor.tsx';
import { MockFileMenu } from './MockFileMenu.tsx';
import { isValidStatus, type MockRule, methodLabel, newMockRule, shadowingRule } from './mock-rules.ts';
import { PANEL_FIELD, PANEL_FOOTER } from './panel-classes.ts';
import type { MocksState } from './useMocks.ts';
import type { NetworkState } from './useNetwork.ts';

const FIRST_ERROR_STATUS = 400;

export type MocksPanelProps = { mocks: MocksState; network: NetworkState };

export function MocksPanel({ mocks, network }: MocksPanelProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');

  if (mocks.editing !== undefined) {
    return <MockEditor key={mocks.editing.id} rule={mocks.editing} mocks={mocks} network={network} />;
  }

  const shown = mocks.rules.filter((rule) => rule.urlPart.toLowerCase().includes(filter.toLowerCase()));
  const onCount = mocks.rules.filter((rule) => rule.isOn).length;
  const hitCount = Object.values(mocks.hits).reduce((sum, count) => sum + count, 0);

  return (
    <>
      <div className="flex gap-2">
        <SearchInput
          value={filter}
          onValueChange={setFilter}
          placeholder={t('debugger.mocks.filter')}
          aria-label={t('debugger.mocks.filter')}
          className={PANEL_FIELD}
        />
        <Button type="button" size="sm" onClick={() => mocks.edit(newMockRule(crypto.randomUUID()))}>
          <Plus aria-hidden />
          {t('debugger.mocks.new')}
        </Button>
        <MockFileMenu mocks={mocks} />
      </div>
      <MockingNotice mocks={mocks} />
      <div className={cn('flex min-h-0 flex-1 flex-col', !mocks.isMocking && 'opacity-55')}>
        <RuleList mocks={mocks} rules={shown} hasAny={mocks.rules.length > 0} />
      </div>
      <footer className={PANEL_FOOTER}>
        <span className="truncate tabular-nums">
          {mocks.isMocking
            ? t('debugger.mocks.onSummary', { on: onCount, total: mocks.rules.length })
            : t('debugger.mocks.pausedSummary')}{' '}
          · {t('debugger.mocks.hitsSummary', { count: hitCount })}
        </span>
      </footer>
    </>
  );
}

/**
 * The switch for every rule sits where the eye lands first: paused, no rule answers, whatever its own switch says.
 */
function MockingNotice({ mocks }: { mocks: MocksState }) {
  const { t } = useTranslation();

  if (!mocks.isMocking) {
    return (
      <div className="flex items-center gap-2 rounded-lg bg-paused/10 p-2 leading-relaxed">
        <Pause aria-hidden className="size-3.5 shrink-0 text-paused" />
        <span className="flex-1">{t('debugger.mocks.paused')}</span>
        <Button type="button" size="xs" variant="outline" onClick={() => mocks.changeMocking(true)}>
          {t('debugger.mocks.resume')}
        </Button>
      </div>
    );
  }

  return (
    <div className="flex items-start gap-2 rounded-lg bg-edited/10 p-2 leading-relaxed">
      <Globe aria-hidden className="mt-0.5 size-3.5 shrink-0 text-edited" />
      <span className="flex-1">{t('debugger.mocks.global')}</span>
      <Switch
        size="sm"
        checked
        onCheckedChange={mocks.changeMocking}
        aria-label={t('debugger.mocks.pause')}
        title={t('debugger.mocks.pause')}
        className="mt-0.5"
      />
    </div>
  );
}

type RuleListProps = { mocks: MocksState; rules: readonly MockRule[]; hasAny: boolean };

const MOVE_KEYS: Readonly<Record<string, number>> = { ArrowUp: -1, ArrowDown: 1 };

const ruleIdAt = (x: number, y: number): string | undefined =>
  document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-rule-id]')?.dataset.ruleId;

/**
 * Dragging follows the pointer rather than HTML drag and drop, which the app window keeps for files dropped on it.
 */
function RuleList({ mocks, rules, hasAny }: RuleListProps) {
  const { t } = useTranslation();
  const [dragged, setDragged] = useState<string>();
  const [target, setTarget] = useState<string>();
  const indexOf = (id: string) => mocks.rules.findIndex((rule) => rule.id === id);

  const grip: RuleGrip = {
    onPointerDown: (id, event) => {
      event.currentTarget.setPointerCapture(event.pointerId);
      setDragged(id);
    },
    onPointerMove: (event) => {
      if (dragged !== undefined) setTarget(ruleIdAt(event.clientX, event.clientY));
    },
    onPointerUp: () => {
      if (dragged !== undefined && target !== undefined && target !== dragged) mocks.move(dragged, indexOf(target));
      setDragged(undefined);
      setTarget(undefined);
    },
    onKeyDown: (id, event) => {
      const offset = MOVE_KEYS[event.key];
      if (!event.altKey || offset === undefined) return;

      event.preventDefault();
      mocks.move(id, indexOf(id) + offset);
    },
  };

  if (rules.length === 0) {
    return (
      <p className="flex-1 p-2 text-muted-foreground">
        {t(hasAny ? 'debugger.mocks.noMatch' : 'debugger.mocks.empty')}
      </p>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-px overflow-auto">
      {rules.map((rule) => (
        <RuleRow
          key={rule.id}
          rule={rule}
          mocks={mocks}
          grip={grip}
          isDropTarget={target === rule.id && target !== dragged}
        />
      ))}
    </div>
  );
}

type RuleGrip = {
  onPointerDown: (id: string, event: PointerEvent<HTMLButtonElement>) => void;
  onPointerMove: (event: PointerEvent<HTMLButtonElement>) => void;
  onPointerUp: () => void;
  onKeyDown: (id: string, event: KeyboardEvent<HTMLButtonElement>) => void;
};

type RuleRowProps = { rule: MockRule; mocks: MocksState; grip: RuleGrip; isDropTarget: boolean };

function RuleRow({ rule, mocks, grip, isDropTarget }: RuleRowProps) {
  const { t } = useTranslation();
  const shadowing = rule.isOn ? shadowingRule(mocks.rules, rule) : undefined;
  const isError = !isValidStatus(rule.status) || rule.status >= FIRST_ERROR_STATUS;
  const switchLabel = t(rule.isOn ? 'debugger.mocks.turnOff' : 'debugger.mocks.turnOn');

  return (
    <div
      data-rule-id={rule.id}
      className={cn(
        'grid grid-cols-[auto_auto_auto_minmax(0,1fr)_auto] items-center gap-x-2 gap-y-0.5 rounded-md py-1.5 pr-2 pl-0.5 hover:bg-accent',
        isDropTarget && 'bg-accent ring-1 ring-primary/40',
      )}
    >
      <button
        type="button"
        aria-label={t('debugger.mocks.move')}
        title={t('debugger.mocks.move')}
        className="row-span-2 cursor-grab touch-none self-stretch rounded-sm px-0.5 text-muted-foreground hover:text-foreground active:cursor-grabbing"
        onPointerDown={(event) => grip.onPointerDown(rule.id, event)}
        onPointerMove={grip.onPointerMove}
        onPointerUp={grip.onPointerUp}
        onKeyDown={(event) => grip.onKeyDown(rule.id, event)}
      >
        <GripVertical aria-hidden className="size-3.5" />
      </button>
      <Switch
        size="sm"
        checked={rule.isOn}
        onCheckedChange={(isOn) => mocks.switchRule(rule.id, isOn)}
        aria-label={switchLabel}
        title={switchLabel}
      />
      <button
        type="button"
        title={rule.urlPart}
        onClick={() => mocks.edit(rule)}
        className={cn('col-span-3 grid grid-cols-subgrid text-left', !rule.isOn && 'opacity-55')}
      >
        <span className="font-mono text-muted-foreground">{methodLabel(rule, t('debugger.mocks.anyMethod'))}</span>
        <span className="truncate font-medium font-mono">{rule.urlPart || t('debugger.mocks.untitled')}</span>
        <span className={cn('font-mono tabular-nums', isError && 'text-destructive')}>{rule.status}</span>
      </button>
      <span className="col-span-3 col-start-3 flex gap-2 text-muted-foreground tabular-nums">
        <RuleHits rule={rule} count={mocks.hits[rule.id] ?? 0} />
        {shadowing === undefined ? (
          <RuleDetail rule={rule} scriptError={mocks.scriptErrors.get(rule.id)} />
        ) : (
          <span className="truncate text-destructive">{t('debugger.mocks.shadowed', { rule: shadowing.urlPart })}</span>
        )}
      </span>
    </div>
  );
}

function RuleHits({ rule, count }: { rule: MockRule; count: number }) {
  const { t } = useTranslation();

  if (!rule.isOn) return <span>{t('debugger.mocks.off')}</span>;
  return <span className={cn(count > 0 && 'text-edited')}>{t('debugger.mocks.hits', { count })}</span>;
}

function RuleDetail({ rule, scriptError }: { rule: MockRule; scriptError: string | undefined }) {
  const { t } = useTranslation();

  if (scriptError !== undefined) {
    return (
      <span className="truncate text-destructive" title={scriptError}>
        {t('debugger.mocks.scriptError')}
      </span>
    );
  }
  return <span className="truncate">{bodyDetail(rule, t)}</span>;
}

function bodyDetail(rule: MockRule, t: ReturnType<typeof useTranslation>['t']): string {
  if (rule.delayMilliseconds > 0) return t('debugger.mocks.delay', { milliseconds: rule.delayMilliseconds });
  if (rule.bodyMode === 'javascript') return t('debugger.mocks.script');

  const size = formatBytes(new TextEncoder().encode(rule.body).length);

  return t(rule.body === '' ? 'debugger.mocks.emptyBody' : 'debugger.mocks.bodySize', { size });
}
