import { cn } from 'cn';
import { X } from 'lucide-react';
import { type KeyboardEvent, useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Input } from '@/components/ui/input.tsx';
import { useStoredList } from '@/components/useStoredList.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PANEL_FIELD } from './panel-classes.ts';
import { SidebarSection } from './SidebarSection.tsx';
import type { DebuggerState, Variable } from './useDebugger.ts';
import { type VariableActions, VariableTree } from './VariableTree.tsx';
import { withWatch } from './watch-expressions.ts';

export type WatchSectionProps = {
  debug: Pick<DebuggerState, 'evaluate' | 'frames'>;
  actions: VariableActions;
};

/**
 * Values are evaluated again on every pause and frame change; while running there is no frame to evaluate in.
 */
export function WatchSection({ debug, actions }: WatchSectionProps) {
  const { t } = useTranslation();
  const { list: expressions, update } = useStoredList('toolbox.debugger.watches', isText);
  const [values, setValues] = useState<ReadonlyMap<string, Variable>>(new Map());
  const [draft, setDraft] = useState('');
  const { evaluate, frames } = debug;
  const isPaused = frames !== undefined;

  useEffect(() => {
    let isCurrent = true;
    if (frames === undefined) return;

    Promise.all(expressions.map(async (expression) => [expression, await evaluate(expression)] as const))
      .then((evaluated) => {
        if (isCurrent)
          setValues(new Map(evaluated.flatMap(([name, value]) => (value === undefined ? [] : [[name, value]]))));
      })
      .catch((error: unknown) => toast.error(t('debugger.commandFailed'), { description: String(error) }));

    return () => {
      isCurrent = false;
    };
  }, [expressions, evaluate, frames, t]);

  function shownVariable(expression: string): Variable {
    const fallback = t(isPaused ? 'debugger.watch.unavailable' : 'debugger.watch.waiting');

    return (
      (isPaused ? values.get(expression) : undefined) ?? { name: expression, value: fallback, objectId: undefined }
    );
  }

  function addOnEnter(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Escape') setDraft('');
    if (event.key !== 'Enter') return;

    update((current) => withWatch(current, draft));
    setDraft('');
  }

  return (
    <SidebarSection id="watch" title={t('debugger.watch.title')} count={expressions.length}>
      <ul className="flex flex-col">
        {expressions.map((expression) => (
          <li key={expression} className="group flex min-w-0 items-start gap-1">
            <div className="min-w-0 flex-1">
              <VariableTree variables={[shownVariable(expression)]} owner={undefined} actions={actions} />
            </div>
            <button
              type="button"
              aria-label={t('debugger.watch.remove', { expression })}
              title={t('debugger.watch.remove', { expression })}
              onClick={() => update((current) => current.filter((known) => known !== expression))}
              className="mt-0.5 shrink-0 rounded p-0.5 text-muted-foreground opacity-0 hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
            >
              <X aria-hidden className="size-3" />
            </button>
          </li>
        ))}
      </ul>
      <Input
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={addOnEnter}
        placeholder={t('debugger.watch.add')}
        aria-label={t('debugger.watch.add')}
        className={cn(PANEL_FIELD, 'font-mono')}
      />
    </SidebarSection>
  );
}

const isText = (value: unknown): value is string => typeof value === 'string';
