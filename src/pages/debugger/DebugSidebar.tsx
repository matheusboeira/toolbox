import { cn } from 'cn';
import { useState } from 'react';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { BreakpointList } from './BreakpointList.tsx';
import { isEditableScope } from './edit-value.ts';
import { SidebarSection } from './SidebarSection.tsx';
import { isLibrarySource } from './scripts.ts';
import type { DebuggerState, Frame } from './useDebugger.ts';
import { VariableTree } from './VariableTree.tsx';

const SCOPE_TYPES = ['local', 'closure', 'block', 'script', 'catch', 'with', 'module', 'eval'] as const;

const isScopeType = (type: string): type is (typeof SCOPE_TYPES)[number] => SCOPE_TYPES.some((known) => known === type);

export type DebugSidebarProps = { debug: DebuggerState; onOpen: (sourceUrl: string, line: number) => void };

/**
 * Breakpoints stay at the foot at all times; the stack and variables fill the space above while paused.
 */
export function DebugSidebar({ debug, onOpen }: DebugSidebarProps) {
  const { t } = useTranslation();
  const { frames, scopes } = debug;
  const actions = { loadChildren: debug.loadChildren, editValue: debug.editValue };

  return (
    <aside className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card text-xs">
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
        {frames === undefined ? (
          <p className="text-muted-foreground text-sm">
            {t(debug.tabId === undefined ? 'debugger.pickTab' : 'debugger.running')}
          </p>
        ) : (
          <>
            <CallStack frames={frames} frameIndex={debug.frameIndex} onSelect={debug.selectFrame} />
            {scopes.map((scope) => (
              <SidebarSection
                key={scope.id}
                id={`scope-${scope.type}`}
                title={isScopeType(scope.type) ? t(`debugger.scopes.${scope.type}`) : scope.type}
                count={scope.variables.length}
              >
                <VariableTree
                  variables={scope.variables}
                  owner={isEditableScope(scope.type) ? { type: 'scope', scopeNumber: scope.scopeNumber } : undefined}
                  actions={actions}
                />
              </SidebarSection>
            ))}
          </>
        )}
      </div>
      <div className="max-h-[40%] shrink-0 overflow-y-auto border-t p-3">
        <BreakpointList
          breakpoints={debug.breakpoints}
          onSwitch={debug.switchBreakpoint}
          onRemoveAll={debug.removeAllBreakpoints}
          onOpen={onOpen}
        />
      </div>
    </aside>
  );
}

type CallStackProps = { frames: readonly Frame[]; frameIndex: number; onSelect: (index: number) => void };

/**
 * Library frames fold into one line, except the one selected, which stays where it is.
 */
function CallStack({ frames, frameIndex, onSelect }: CallStackProps) {
  const { t } = useTranslation();
  const [isLibraryShown, setIsLibraryShown] = useState(false);
  const libraryCount = frames.filter((frame) => isLibrarySource(frame.sourceUrl)).length;
  const shown = frames
    .map((frame, index) => ({ frame, index }))
    .filter(({ frame, index }) => isLibraryShown || index === frameIndex || !isLibrarySource(frame.sourceUrl));

  return (
    <SidebarSection id="stack" title={t('debugger.callStack')} count={frames.length}>
      {shown.map(({ frame, index }) => (
        <button
          key={frame.callFrameId}
          type="button"
          title={frame.sourceUrl}
          onClick={() => onSelect(index)}
          className={cn(
            'flex min-w-0 justify-between gap-2 rounded-md px-2 py-1 text-left hover:bg-accent',
            index === frameIndex && 'bg-accent',
            isLibrarySource(frame.sourceUrl) && 'text-muted-foreground',
          )}
        >
          <span className="truncate font-mono">{frame.name || t('debugger.anonymous')}</span>
          <span className="shrink-0 text-muted-foreground">
            {fileOf(frame.sourceUrl)}:{frame.line + 1}
          </span>
        </button>
      ))}
      {libraryCount > 0 && (
        <button
          type="button"
          onClick={() => setIsLibraryShown(!isLibraryShown)}
          className="rounded-md px-2 py-1 text-left text-muted-foreground hover:bg-accent hover:text-foreground"
        >
          {isLibraryShown
            ? t('debugger.libraryFrames.hide')
            : t('debugger.libraryFrames.show', { count: libraryCount })}
        </button>
      )}
    </SidebarSection>
  );
}

const fileOf = (url: string): string | undefined =>
  url
    .replace(/[?#].*$/, '')
    .split('/')
    .at(-1);
