import { useEffect, useState } from 'react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ColumnHandle } from './ColumnHandle.tsx';
import { FILES_COLUMN, SIDEBAR_COLUMN } from './column-widths.ts';
import { DebugSidebar } from './DebugSidebar.tsx';
import { DebugToolbar } from './DebugToolbar.tsx';
import { PanelToggles } from './PanelToggles.tsx';
import { SourceList } from './SourceList.tsx';
import { SourceSearchBar } from './SourceSearchBar.tsx';
import { SourceView } from './SourceView.tsx';
import { type DebuggerState, useDebugger } from './useDebugger.ts';
import { useDebuggerKeys } from './useDebuggerKeys.ts';
import { usePanelLayout } from './usePanelLayout.ts';
import { usePanelOpen } from './usePanelOpen.ts';
import type { ValueSource } from './useValueHover.ts';

const SEARCH_PAUSE_MILLISECONDS = 200;

type Picked = { url: string; line: number | undefined };

export default function DebuggerPage() {
  const { t } = useTranslation();
  const [browser, setBrowser] = useState<Browser>(BROWSERS[0]);
  const [picked, setPicked] = useState<Picked>();
  const [query, setQuery] = useState('');
  const [searchFocusKey, setSearchFocusKey] = useState(-1);
  const [isFilesOpen, toggleFiles] = usePanelOpen('toolbox.debugger.isFilesOpen');
  const [isSidebarOpen, toggleSidebar] = usePanelOpen('toolbox.debugger.isSidebarOpen');
  const settledQuery = useDebouncedValue(query, SEARCH_PAUSE_MILLISECONDS);
  const debug = useDebugger();
  const { frame } = debug;
  const shownUrl = picked?.url ?? frame?.sourceUrl;
  const valueSource = valueSourceOf(debug, shownUrl);
  const hasSourceColumn = isFilesOpen || settledQuery.trim() !== '';
  const layout = usePanelLayout({ isFilesOpen: hasSourceColumn, isSidebarOpen });

  useEffect(() => {
    if (frame !== undefined) setPicked({ url: frame.sourceUrl, line: frame.line });
  }, [frame]);

  useDebuggerKeys(debug.step, () => setSearchFocusKey((current) => current + 1));

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <DebugToolbar browser={browser} onBrowserChange={setBrowser} debug={debug} />
      {debug.status === 'connected' ? (
        <div className="grid min-h-0 flex-1 grid-rows-[auto_minmax(0,1fr)] gap-y-4" style={layout.style}>
          <div className="flex gap-2 [grid-area:search]">
            <div className="min-w-0 flex-1">
              <SourceSearchBar query={query} onQueryChange={setQuery} focusKey={searchFocusKey} />
            </div>
            <PanelToggles
              isFilesOpen={isFilesOpen}
              onToggleFiles={toggleFiles}
              isSidebarOpen={isSidebarOpen}
              onToggleSidebar={toggleSidebar}
            />
          </div>
          {isSidebarOpen && (
            <>
              <div className="grid [grid-area:sidebar-handle]">
                <ColumnHandle
                  label={t('debugger.resize.sidebar')}
                  side="end"
                  limits={SIDEBAR_COLUMN}
                  width={layout.sidebar.width}
                  onChange={layout.sidebar.onChange}
                />
              </div>
              <div className="grid min-h-0 [grid-area:sidebar]">
                <DebugSidebar debug={debug} />
              </div>
            </>
          )}
          {hasSourceColumn && (
            <>
              <div className="grid [grid-area:files-handle]">
                <ColumnHandle
                  label={t('debugger.resize.files')}
                  side="start"
                  limits={FILES_COLUMN}
                  width={layout.files.width}
                  onChange={layout.files.onChange}
                />
              </div>
              <div className="grid min-h-0 [grid-area:files]">
                <SourceList
                  sources={debug.sources}
                  shownUrl={shownUrl}
                  isFilesOpen={isFilesOpen}
                  query={settledQuery}
                  onPick={(url, line) => setPicked({ url, line })}
                />
              </div>
            </>
          )}
          <div className="grid min-h-0 [grid-area:code]">
            <SourceView
              source={debug.sources.get(shownUrl ?? '')}
              pausedLine={frame?.sourceUrl === shownUrl ? frame?.line : undefined}
              revealLine={picked?.url === shownUrl ? picked?.line : undefined}
              highlight={settledQuery}
              breakpoints={debug.breakpoints}
              onToggleBreakpoint={debug.toggleBreakpoint}
              valueSource={valueSource}
              lineEditing={{ lineEdits: debug.lineEdits, editLine: debug.editLine }}
            />
          </div>
        </div>
      ) : (
        <DebugSetup browser={browser} />
      )}
    </div>
  );
}

function valueSourceOf(debug: DebuggerState, shownUrl: string | undefined): ValueSource | undefined {
  const { frame } = debug;
  if (frame === undefined || frame.sourceUrl !== shownUrl) return undefined;

  return {
    frameId: frame.callFrameId,
    evaluate: debug.evaluate,
    actions: { loadChildren: debug.loadChildren, editValue: debug.editValue },
  };
}

function DebugSetup({ browser }: { browser: Browser }) {
  const { t } = useTranslation();

  return (
    <section className="flex flex-col gap-2 rounded-xl border border-dashed p-8 text-sm">
      <p className="font-medium">{t('debugger.setup.title')}</p>
      <p className="text-muted-foreground">{t(`debugger.setup.${browser}`)}</p>
      <p className="text-muted-foreground">{t('debugger.setup.allow')}</p>
    </section>
  );
}
