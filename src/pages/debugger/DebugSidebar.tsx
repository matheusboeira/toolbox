import { cn } from 'cn';
import { useRef, useState } from 'react';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { BreakpointList } from './BreakpointList.tsx';
import { BREAKPOINTS_SHARE, storedShare } from './breakpoint-groups.ts';
import { isEditableScope } from './edit-value.ts';
import { RowHandle } from './RowHandle.tsx';
import { SidebarSection } from './SidebarSection.tsx';
import { isLibrarySource, type RuleEditing } from './scripts.ts';
import type { DebuggerState, Frame } from './useDebugger.ts';
import { VariableTree } from './VariableTree.tsx';
import { WatchSection } from './WatchSection.tsx';

const SCOPE_TYPES = ['local', 'closure', 'block', 'script', 'catch', 'with', 'module', 'eval'] as const;

const isScopeType = (type: string): type is (typeof SCOPE_TYPES)[number] => SCOPE_TYPES.some((known) => known === type);

const SHARE_STORAGE_KEY = 'toolbox.debugger.breakpointsShare';

export type DebugSidebarProps = {
  debug: DebuggerState;
  onOpen: (sourceUrl: string, line: number) => void;
  ruleEditing: RuleEditing | undefined;
  onRuleEditingChange: (editing: RuleEditing | undefined) => void;
};

/**
 * Breakpoints stay at the foot at all times. While running, the watched expressions take only their height and the
 * breakpoints the rest; while paused, the stack and variables fill the space above a split that can be dragged.
 */
export function DebugSidebar({ debug, onOpen, ruleEditing, onRuleEditingChange }: DebugSidebarProps) {
  const { t } = useTranslation();
  const { frames, scopes } = debug;
  const actions = { loadChildren: debug.loadChildren, editValue: debug.editValue };
  const asideRef = useRef<HTMLElement>(null);
  const isPaused = frames !== undefined;
  const [breakpointsShare, setBreakpointsShare] = useState(() => storedShare(readStored(SHARE_STORAGE_KEY)));

  function changeBreakpointsShare(share: number) {
    setBreakpointsShare(share);
    writeStored(SHARE_STORAGE_KEY, String(share));
  }

  return (
    <aside ref={asideRef} className="flex min-h-0 flex-1 flex-col overflow-hidden text-xs">
      <div
        className={cn('flex min-h-0 flex-col gap-3 overflow-y-auto p-3', isPaused ? 'flex-1' : 'max-h-1/2 shrink-0')}
      >
        {frames === undefined ? (
          <p className="text-muted-foreground">
            {t(debug.tabId === undefined ? 'debugger.pickTab' : 'debugger.running')}
          </p>
        ) : (
          <CallStack frames={frames} frameIndex={debug.frameIndex} onSelect={debug.selectFrame} />
        )}
        <WatchSection debug={debug} actions={actions} />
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
      </div>
      {isPaused && (
        <RowHandle
          label={t('debugger.breakpoints.resize')}
          containerRef={asideRef}
          share={breakpointsShare}
          limits={BREAKPOINTS_SHARE}
          onChange={changeBreakpointsShare}
        />
      )}
      <div
        style={isPaused ? { height: `${breakpointsShare * 100}%` } : undefined}
        className={cn('min-h-20 overflow-y-auto p-3 pt-1', isPaused ? 'shrink-0' : 'flex-1')}
      >
        <BreakpointList
          breakpoints={debug.breakpoints}
          sources={debug.sources}
          onSwitch={debug.switchBreakpoint}
          onRemoveAll={debug.removeAllBreakpoints}
          areActive={debug.areBreakpointsActive}
          onActivate={debug.activateBreakpoints}
          onOpen={onOpen}
          rules={{ editing: ruleEditing, onEditingChange: onRuleEditingChange, onSet: debug.setBreakpointRule }}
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
            index === frameIndex && 'bg-selected',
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
