import { ArrowDownToDot, ArrowUpFromDot, LocateFixed, Pause, Play, RedoDot } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import { ButtonGroup } from '@/components/ui/button-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { DebuggerState } from './useDebugger.ts';

const STEP_BUTTONS = [
  { kind: 'stepOver', icon: RedoDot, key: 'F10' },
  { kind: 'stepInto', icon: ArrowDownToDot, key: 'F11' },
  { kind: 'stepOut', icon: ArrowUpFromDot, key: '⇧F11' },
] as const;

export type RunControlsProps = { debug: DebuggerState; onRevealPaused: () => void };

export function RunControls({ debug, onRevealPaused }: RunControlsProps) {
  const { t } = useTranslation();
  const top = debug.frames?.[0];
  const isPaused = top !== undefined;
  const hasTab = debug.status === 'connected' && debug.tabId !== undefined;

  return (
    <div className="ml-auto flex items-center gap-1">
      {hasTab && <RunStatus debug={debug} onRevealPaused={onRevealPaused} />}
      <ButtonGroup aria-label={t('debugger.steps.label')}>
        {isPaused ? (
          <Button
            type="button"
            size="icon"
            aria-label={t('debugger.steps.resume')}
            title={`${t('debugger.steps.resume')} (F5)`}
            onClick={() => debug.step('resume')}
          >
            <Play aria-hidden />
          </Button>
        ) : (
          <Button
            type="button"
            variant="outline"
            size="icon"
            disabled={!hasTab}
            aria-label={t('debugger.steps.pause')}
            title={t('debugger.steps.pause')}
            onClick={debug.pause}
          >
            <Pause aria-hidden />
          </Button>
        )}
        {STEP_BUTTONS.map(({ kind, icon: Icon, key }) => (
          <Button
            key={kind}
            type="button"
            variant="outline"
            size="icon"
            disabled={!isPaused}
            aria-label={t(`debugger.steps.${kind}`)}
            title={`${t(`debugger.steps.${kind}`)} (${key})`}
            onClick={() => debug.step(kind)}
          >
            <Icon aria-hidden />
          </Button>
        ))}
      </ButtonGroup>
    </div>
  );
}

function RunStatus({ debug, onRevealPaused }: RunControlsProps) {
  const { t } = useTranslation();
  const top = debug.frames?.[0];

  if (top === undefined) {
    return (
      <span className="mr-2 flex items-center gap-2 text-muted-foreground text-sm">
        <span aria-hidden className="size-2 rounded-full bg-primary" />
        {t('debugger.status.running')}
      </span>
    );
  }

  const place = `${top.sourceUrl
    .replace(/[?#].*$/, '')
    .split('/')
    .at(-1)}:${top.line + 1}`;

  return (
    <button
      type="button"
      title={t('debugger.status.reveal')}
      onClick={onRevealPaused}
      className="mr-2 flex h-8 max-w-80 items-center gap-2 cursor-pointer rounded-full bg-primary/15 px-3 text-sm hover:bg-primary/25"
    >
      <Pause aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate">{t(`debugger.status.${debug.pauseReason}`, { place })}</span>
      <LocateFixed aria-hidden className="size-3.5 shrink-0 opacity-70" />
    </button>
  );
}
