import { cn } from 'cn';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isEditableScope } from './edit-value.ts';
import type { DebuggerState } from './useDebugger.ts';
import { VariableTree } from './VariableTree.tsx';

const SCOPE_TYPES = ['local', 'closure', 'block', 'script', 'catch', 'with', 'module', 'eval'] as const;

const isScopeType = (type: string): type is (typeof SCOPE_TYPES)[number] => SCOPE_TYPES.some((known) => known === type);

export type DebugSidebarProps = { debug: DebuggerState };

export function DebugSidebar({ debug }: DebugSidebarProps) {
  const { t } = useTranslation();
  const { frames, frameIndex, scopes } = debug;
  const actions = { loadChildren: debug.loadChildren, editValue: debug.editValue };

  if (frames === undefined) {
    return (
      <aside className="rounded-xl border border-dashed p-4 text-muted-foreground text-sm">
        {t(debug.tabId === undefined ? 'debugger.pickTab' : 'debugger.running')}
      </aside>
    );
  }

  return (
    <aside className="flex min-h-0 flex-col gap-4 overflow-y-auto rounded-xl border bg-card p-3 text-xs">
      <section aria-label={t('debugger.callStack')} className="flex flex-col gap-1">
        <h2 className="font-medium text-muted-foreground">{t('debugger.callStack')}</h2>
        {frames.map((frame, index) => {
          const file = frame.sourceUrl
            .replace(/[?#].*$/, '')
            .split('/')
            .at(-1);

          return (
            <button
              key={frame.callFrameId}
              type="button"
              title={frame.sourceUrl}
              onClick={() => debug.selectFrame(index)}
              className={cn(
                'flex min-w-0 justify-between gap-2 rounded-md px-2 py-1 text-left hover:bg-accent',
                index === frameIndex && 'bg-accent',
              )}
            >
              <span className="truncate font-mono">{frame.name || t('debugger.anonymous')}</span>
              <span className="shrink-0 text-muted-foreground">
                {file}:{frame.line + 1}
              </span>
            </button>
          );
        })}
      </section>
      {scopes.map((scope) => (
        <section key={scope.id} className="flex flex-col gap-1">
          <h2 className="font-medium text-muted-foreground">
            {isScopeType(scope.type) ? t(`debugger.scopes.${scope.type}`) : scope.type}
          </h2>
          <VariableTree
            variables={scope.variables}
            owner={isEditableScope(scope.type) ? { type: 'scope', scopeNumber: scope.scopeNumber } : undefined}
            actions={actions}
          />
        </section>
      ))}
    </aside>
  );
}
