import { useEffect, useState } from 'react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { DebugSidebar } from './DebugSidebar.tsx';
import { DebugToolbar } from './DebugToolbar.tsx';
import { SourceList } from './SourceList.tsx';
import { SourceSearchBar, type SourceSearchMode } from './SourceSearchBar.tsx';
import { SourceView } from './SourceView.tsx';
import { useDebugger } from './useDebugger.ts';
import { useDebuggerKeys } from './useDebuggerKeys.ts';

const SEARCH_PAUSE_MILLISECONDS = 200;

type Picked = { url: string; line: number | undefined };

export default function DebuggerPage() {
  const [browser, setBrowser] = useState<Browser>(BROWSERS[0]);
  const [picked, setPicked] = useState<Picked>();
  const [searchMode, setSearchMode] = useState<SourceSearchMode>('files');
  const [query, setQuery] = useState('');
  const [searchFocusKey, setSearchFocusKey] = useState(-1);
  const settledQuery = useDebouncedValue(query, SEARCH_PAUSE_MILLISECONDS);
  const debug = useDebugger();
  const { frame } = debug;
  const shownUrl = picked?.url ?? frame?.sourceUrl;
  const isCodeSearch = searchMode === 'code';

  useEffect(() => {
    if (frame !== undefined) setPicked({ url: frame.sourceUrl, line: frame.line });
  }, [frame]);

  useDebuggerKeys(debug.step, () => {
    setSearchMode('code');
    setSearchFocusKey((current) => current + 1);
  });

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <DebugToolbar browser={browser} onBrowserChange={setBrowser} debug={debug} />
      {debug.status !== 'connected' && <DebugSetup browser={browser} />}
      {debug.status === 'connected' && (
        <div className="grid min-h-0 flex-1 grid-cols-[16rem_minmax(0,1fr)_18rem] grid-rows-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 max-xl:grid-cols-[13rem_minmax(0,1fr)_15rem]">
          <div className="col-span-2">
            <SourceSearchBar
              mode={searchMode}
              onModeChange={setSearchMode}
              query={query}
              onQueryChange={setQuery}
              focusKey={searchFocusKey}
            />
          </div>
          <div className="row-span-2 grid min-h-0">
            <DebugSidebar debug={debug} />
          </div>
          <SourceList
            sources={debug.sources}
            shownUrl={shownUrl}
            mode={searchMode}
            query={isCodeSearch ? settledQuery : query}
            onPick={(url, line) => setPicked({ url, line })}
          />
          <SourceView
            source={debug.sources.get(shownUrl ?? '')}
            pausedLine={frame?.sourceUrl === shownUrl ? frame?.line : undefined}
            revealLine={picked?.url === shownUrl ? picked?.line : undefined}
            highlight={isCodeSearch ? settledQuery : ''}
            breakpoints={debug.breakpoints}
            onToggleBreakpoint={debug.toggleBreakpoint}
          />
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
