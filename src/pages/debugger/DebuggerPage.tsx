import { useEffect, useEffectEvent, useState } from 'react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import type { ContentOptions, FoundFile } from '@/api/search.ts';
import { useLiveIndicator, usePageCommands } from '@/components/page-activity.ts';
import { useSidePanel } from '@/components/side-panel.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { EVERY_FILE, type FileScope } from '@/lib/file-scope.ts';
import { hasShapeOf, isOneOf, isString } from '@/lib/stored-value.ts';
import { ColumnHandle } from './ColumnHandle.tsx';
import { ConnectChoices } from './ConnectChoices.tsx';
import { FILES_COLUMN, SIDEBAR_COLUMN } from './column-widths.ts';
import { DebugToolbar } from './DebugToolbar.tsx';
import { debuggerCommands } from './debugger-commands.ts';
import { type ProjectPlace, withDiskHits } from './disk-hits.ts';
import { editedFiles } from './edited-files.ts';
import { isListedFile } from './file-rows.ts';
import { NoSourceOpen } from './NoSourceOpen.tsx';
import { type Place, recentUrls, unsavedUrls } from './open-files.ts';
import { QuickOpen } from './QuickOpen.tsx';
import { SidePanel } from './SidePanel.tsx';
import { SourceList } from './SourceList.tsx';
import { SourceTabs } from './SourceTabs.tsx';
import { SourceView } from './SourceView.tsx';
import { breakpointKey, type RuleEditing } from './scripts.ts';
import {
  PLAIN_TEXT,
  type SourceQuery,
  type SourceSearch,
  scopeMatcher,
  searchSources,
  textPattern,
} from './search-sources.ts';
import { type DebuggerState, useDebugger } from './useDebugger.ts';
import { useDebuggerKeys } from './useDebuggerKeys.ts';
import { useDiskFiles } from './useDiskFiles.ts';
import { useDiskSearch } from './useDiskSearch.ts';
import { useOpenFiles } from './useOpenFiles.ts';
import { usePanelLayout } from './usePanelLayout.ts';
import { usePanelOpen } from './usePanelOpen.ts';
import { useProjectFolder } from './useProjectFolder.ts';
import type { ValueSource } from './useValueHover.ts';

const whenListed = (sources: ReadonlyMap<string, unknown>, url: string | undefined, reveal: () => void) =>
  isListedFile(sources, url) ? reveal : undefined;

export default function DebuggerPage() {
  const { t } = useTranslation();
  const [browser, setBrowser] = useStoredValue<Browser>('toolbox.debugger.browser', BROWSERS[0], isOneOf(BROWSERS));
  const [query, setQuery] = useStoredValue('toolbox.debugger.search.query', '', isString);
  const [scope, setScope] = useStoredValue<FileScope>(
    'toolbox.debugger.search.scope',
    EVERY_FILE,
    hasShapeOf(EVERY_FILE),
  );
  const [options, setOptions] = useStoredValue<ContentOptions>(
    'toolbox.debugger.search.options',
    PLAIN_TEXT,
    hasShapeOf(PLAIN_TEXT),
  );
  const [searchFocusKey, setSearchFocusKey] = useState(-1);
  const [revealKey, setRevealKey] = useState(0);
  const sidePanel = useSidePanel();
  const isFilesOpen = sidePanel.panel !== undefined;
  const [isSidebarOpen, toggleSidebar, showSidebar] = usePanelOpen('toolbox.debugger.isSidebarOpen');
  const [ruleEditing, setRuleEditing] = useState<RuleEditing>();
  const debug = useDebugger();
  useLiveIndicator(debug.status === 'connected');
  const { frame } = debug;
  const files = useOpenFiles(debug.sources);
  const picked = files.current;
  const shownUrl = picked?.url ?? frame?.sourceUrl;
  const valueSource = valueSourceOf(debug, shownUrl);
  const projectFolder = useProjectFolder(debug.tabOrigin);
  const { project } = projectFolder;
  const pattern = textPattern(query, options);
  const diskFound = useDiskSearch(project?.folder, pattern === undefined ? '' : query, options, 'content');
  const search = settledSearch(debug.sources, { text: query, options, scope }, { project, found: diskFound });
  const diskFiles = useDiskFiles(project?.folder, debug.sources, files.visit);
  const [isQuickOpen, setIsQuickOpen] = useState(false);
  const recent = recentUrls(files, (url) => debug.sources.has(url));
  const layout = usePanelLayout({ isFilesOpen, isSidebarOpen });

  const editedCount = editedFiles(debug.lineEdits.values()).length;
  const { onCountChange } = sidePanel;

  useEffect(() => onCountChange('search', search?.hitCount), [search?.hitCount, onCountChange]);
  useEffect(() => onCountChange('edited', editedCount > 0 ? editedCount : undefined), [editedCount, onCountChange]);

  const followFrame = useEffectEvent(files.follow);

  useEffect(() => {
    if (frame !== undefined) followFrame({ url: frame.sourceUrl, line: frame.line });
  }, [frame]);

  function openQuickOpen() {
    if (debug.status === 'connected') setIsQuickOpen(true);
  }

  function openCodeSearch() {
    sidePanel.show('search');
    setSearchFocusKey((current) => current + 1);
  }

  function revealShownFile() {
    sidePanel.show('files');
    setRevealKey((current) => current + 1);
  }

  const onReveal = whenListed(debug.sources, shownUrl, revealShownFile);

  usePageCommands(
    debuggerCommands(debug, browser, { onQuickOpen: openQuickOpen, onCodeSearch: openCodeSearch, onReveal }),
  );
  useDebuggerKeys(debug.step, {
    onQuickOpen: openQuickOpen,
    onCodeSearch: openCodeSearch,
    onBack: files.goBack,
    onForward: files.goForward,
    onCloseTab: () => {
      if (picked !== undefined) files.close(picked.url);
    },
    onActivateBreakpoints: () => debug.activateBreakpoints(!debug.areBreakpointsActive),
  });

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      {isQuickOpen && (
        <QuickOpen
          sources={debug.sources}
          recentUrls={recent}
          project={project}
          onPick={(url) => diskFiles.pick({ url, line: undefined }, files.visitPinned)}
          onClose={() => setIsQuickOpen(false)}
        />
      )}
      <DebugToolbar
        browser={browser}
        onBrowserChange={setBrowser}
        debug={debug}
        onRevealPaused={() => revealPaused(debug, files.visit)}
        panels={{ isSidebarOpen, onToggleSidebar: toggleSidebar }}
        projectFolder={projectFolder}
        onShowEdited={() => sidePanel.show('edited')}
      />
      {debug.status === 'connected' ? (
        <div className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)]" style={layout.style}>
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
              <div className="grid min-h-0 grid-cols-1 [grid-area:sidebar]">
                <SidePanel
                  debug={debug}
                  onOpen={(url, line) => diskFiles.pick({ url, line })}
                  ruleEditing={ruleEditing}
                  onRuleEditingChange={setRuleEditing}
                />
              </div>
            </>
          )}
          {sidePanel.panel !== undefined && (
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
              <div className="grid min-h-0 grid-cols-1 [grid-area:files]">
                <SourceList
                  sources={debug.sources}
                  shownUrl={shownUrl}
                  revealKey={revealKey}
                  panel={sidePanel.panel}
                  searchBar={{
                    query,
                    onQueryChange: setQuery,
                    options,
                    onOptionsChange: setOptions,
                    focusKey: searchFocusKey,
                    onSubmit: (typed) =>
                      pickFirstHit(
                        typed === query
                          ? search
                          : settledSearch(debug.sources, { text: typed, options, scope }, NO_DISK),
                        diskFiles.pick,
                      ),
                  }}
                  scope={scope}
                  onScopeChange={setScope}
                  search={search}
                  edited={{
                    files: editedFiles(debug.lineEdits.values()),
                    onRestore: debug.restoreFile,
                    onRestoreAll: debug.restoreEveryFile,
                  }}
                  onPick={(url, line) => diskFiles.pick({ url, line })}
                  onPickPinned={(url) => diskFiles.pick({ url, line: undefined }, files.visitPinned)}
                />
              </div>
            </>
          )}
          <div className="grid min-h-0 grid-cols-1 [grid-area:code]">
            <SourceView
              source={diskFiles.sourceOf(shownUrl)}
              tabBar={<SourceTabs files={files} unsavedUrls={unsavedUrls(debug.lineEdits)} onReveal={onReveal} />}
              placeholder={<NoSourceOpen recentUrls={recent} onOpen={(url) => files.visit({ url, line: undefined })} />}
              pausedLine={frame?.sourceUrl === shownUrl ? frame?.line : undefined}
              revealLine={picked?.url === shownUrl ? picked?.line : undefined}
              revealCount={files.reveals}
              highlight={pattern}
              breakpoints={debug.breakpoints}
              areBreakpointsActive={debug.areBreakpointsActive}
              onSwitchBreakpoint={debug.switchBreakpoint}
              onEditBreakpointRule={(url, line, rule) => {
                const key = breakpointKey({ sourceUrl: url, line });
                if (!debug.breakpoints.some((breakpoint) => breakpointKey(breakpoint) === key)) {
                  files.pin(url);
                  debug.toggleBreakpoint(url, line);
                }
                showSidebar();
                setRuleEditing({ key, rule });
              }}
              onToggleBreakpoint={(url, line) => {
                files.pin(url);
                debug.toggleBreakpoint(url, line);
              }}
              valueSource={valueSource}
              onGoToDefinition={files.goToDefinition}
              lineEditing={{
                lineEdits: debug.lineEdits,
                editBlock: (url, range, text) => {
                  files.pin(url);
                  return debug.editBlock(url, range, text);
                },
                editFile: (url, text) => {
                  files.pin(url);
                  return debug.editFile(url, text);
                },
                markSaved: debug.markSaved,
                restoreFile: debug.restoreFile,
                reloadPage: debug.reloadPage,
                isReloadPending: debug.isReloadPending,
                isEditingOn: debug.isEditingOn,
                changeEditingOn: debug.changeEditingOn,
                projectFolder,
              }}
            />
          </div>
        </div>
      ) : (
        <ConnectChoices browser={browser} debug={debug} />
      )}
    </div>
  );
}

/**
 * Undefined while there is no query, so nothing counts zero results before a search has run.
 */
const NO_DISK = { project: undefined, found: [] };

function settledSearch(
  sources: DebuggerState['sources'],
  query: SourceQuery,
  disk: { project: ProjectPlace | undefined; found: readonly FoundFile[] },
): SourceSearch | undefined {
  if (query.text.trim() === '') return undefined;

  const search = searchSources(sources.values(), query);
  if (disk.project === undefined) return search;

  const context = { sources: sources.values(), isInScope: scopeMatcher(query.scope) };

  return withDiskHits(search, disk.found, disk.project, context);
}

function pickFirstHit(search: SourceSearch | undefined, pick: (place: Place) => void) {
  const first = search?.files[0];
  const line = first?.hits[0]?.line;

  if (first !== undefined && line !== undefined) pick({ url: first.url, line });
}

function revealPaused(debug: DebuggerState, pick: (place: Place) => void) {
  const top = debug.frames?.[0];

  if (top !== undefined) pick({ url: top.sourceUrl, line: top.line });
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
