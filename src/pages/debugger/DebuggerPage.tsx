import { useEffect, useState } from 'react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { ColumnHandle } from './ColumnHandle.tsx';
import { FILES_COLUMN, SIDEBAR_COLUMN } from './column-widths.ts';
import { DebugSidebar } from './DebugSidebar.tsx';
import { DebugToolbar } from './DebugToolbar.tsx';
import { SourceList } from './SourceList.tsx';
import { SourceSearchBar } from './SourceSearchBar.tsx';
import { SourceView } from './SourceView.tsx';
import { useColumnWidth } from './useColumnWidth.ts';
import { useDebugger } from './useDebugger.ts';
import { useDebuggerKeys } from './useDebuggerKeys.ts';

const SEARCH_PAUSE_MILLISECONDS = 200;

const FILES_OPEN_KEY = 'toolbox.debugger.isFilesOpen';

/**
 * The handles sit in their own 1rem tracks, which also make the gaps between the panels.
 */
const LAYOUT_WITH_FILES = {
  gridTemplateAreas: '"search search search sidebar-handle sidebar" "files files-handle code sidebar-handle sidebar"',
  columns: (files: number, sidebar: number) => `${files}px 1rem minmax(0, 1fr) 1rem ${sidebar}px`,
};

const LAYOUT_WITHOUT_FILES = {
  gridTemplateAreas: '"search sidebar-handle sidebar" "code sidebar-handle sidebar"',
  columns: (_files: number, sidebar: number) => `minmax(0, 1fr) 1rem ${sidebar}px`,
};

type Picked = { url: string; line: number | undefined };

export default function DebuggerPage() {
  const { t } = useTranslation();
  const [browser, setBrowser] = useState<Browser>(BROWSERS[0]);
  const [picked, setPicked] = useState<Picked>();
  const [query, setQuery] = useState('');
  const [searchFocusKey, setSearchFocusKey] = useState(-1);
  const [isFilesOpen, setIsFilesOpen] = useState(() => readStored(FILES_OPEN_KEY) !== 'false');
  const settledQuery = useDebouncedValue(query, SEARCH_PAUSE_MILLISECONDS);
  const debug = useDebugger();
  const { frame } = debug;
  const shownUrl = picked?.url ?? frame?.sourceUrl;
  const hasSourceColumn = isFilesOpen || settledQuery.trim() !== '';
  const layout = hasSourceColumn ? LAYOUT_WITH_FILES : LAYOUT_WITHOUT_FILES;
  const [filesWidth, setFilesWidth] = useColumnWidth('toolbox.debugger.filesWidth', FILES_COLUMN);
  const [sidebarWidth, setSidebarWidth] = useColumnWidth('toolbox.debugger.sidebarWidth', SIDEBAR_COLUMN);

  useEffect(() => {
    if (frame !== undefined) setPicked({ url: frame.sourceUrl, line: frame.line });
  }, [frame]);

  useDebuggerKeys(debug.step, () => setSearchFocusKey((current) => current + 1));

  function toggleFiles() {
    writeStored(FILES_OPEN_KEY, String(!isFilesOpen));
    setIsFilesOpen(!isFilesOpen);
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <DebugToolbar browser={browser} onBrowserChange={setBrowser} debug={debug} />
      {debug.status !== 'connected' && <DebugSetup browser={browser} />}
      {debug.status === 'connected' && (
        <div
          className="grid min-h-0 flex-1 grid-rows-[auto_minmax(0,1fr)] gap-y-4"
          style={{
            gridTemplateAreas: layout.gridTemplateAreas,
            gridTemplateColumns: layout.columns(filesWidth, sidebarWidth),
          }}
        >
          <div className="[grid-area:search]">
            <SourceSearchBar query={query} onQueryChange={setQuery} focusKey={searchFocusKey} />
          </div>
          <div className="grid [grid-area:sidebar-handle]">
            <ColumnHandle
              label={t('debugger.resize.sidebar')}
              side="end"
              limits={SIDEBAR_COLUMN}
              width={sidebarWidth}
              onChange={setSidebarWidth}
            />
          </div>
          <div className="grid min-h-0 [grid-area:sidebar]">
            <DebugSidebar debug={debug} />
          </div>
          {hasSourceColumn && (
            <div className="grid [grid-area:files-handle]">
              <ColumnHandle
                label={t('debugger.resize.files')}
                side="start"
                limits={FILES_COLUMN}
                width={filesWidth}
                onChange={setFilesWidth}
              />
            </div>
          )}
          {hasSourceColumn && (
            <div className="grid min-h-0 [grid-area:files]">
              <SourceList
                sources={debug.sources}
                shownUrl={shownUrl}
                isFilesOpen={isFilesOpen}
                query={settledQuery}
                onPick={(url, line) => setPicked({ url, line })}
              />
            </div>
          )}
          <div className="grid min-h-0 [grid-area:code]">
            <SourceView
              source={debug.sources.get(shownUrl ?? '')}
              pausedLine={frame?.sourceUrl === shownUrl ? frame?.line : undefined}
              revealLine={picked?.url === shownUrl ? picked?.line : undefined}
              highlight={settledQuery}
              breakpoints={debug.breakpoints}
              onToggleBreakpoint={debug.toggleBreakpoint}
              isFilesOpen={isFilesOpen}
              onToggleFiles={toggleFiles}
            />
          </div>
        </div>
      )}
    </div>
  );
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
