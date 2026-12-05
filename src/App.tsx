import { type ComponentType, type LazyExoticComponent, lazy, Suspense, useState, useSyncExternalStore } from 'react';
import { ActivityBar } from '@/components/ActivityBar.tsx';
import { CommandPalette } from '@/components/CommandPalette.tsx';
import { PageSkeleton } from '@/components/PageSkeleton.tsx';
import { PageActivityContext } from '@/components/page-activity.ts';
import { SidePanelContext, useSidePanelState } from '@/components/side-panel.ts';
import { Toaster } from '@/components/ui/sonner.tsx';
import { TooltipProvider } from '@/components/ui/tooltip.tsx';
import { useCommandPalette } from '@/components/useCommandPalette.ts';
import { APP_PAGES, type AppPage, pageFromHash } from '@/lib/app-pages.ts';

const PAGES: Readonly<Record<AppPage, LazyExoticComponent<ComponentType>>> = {
  search: lazy(() => import('./pages/search/SearchPage.tsx')),
  debugger: lazy(() => import('./pages/debugger/DebuggerPage.tsx')),
  json: lazy(() => import('./pages/json/JsonPage.tsx')),
  decoder: lazy(() => import('./pages/decoder/DecoderPage.tsx')),
  ports: lazy(() => import('./pages/ports/PortsPage.tsx')),
  compare: lazy(() => import('./pages/compare/ComparePage.tsx')),
};

function subscribeToHash(onChange: () => void): () => void {
  window.addEventListener('hashchange', onChange);

  return () => window.removeEventListener('hashchange', onChange);
}

const currentHash = (): string => window.location.hash;

/**
 * A page opened once stays mounted, hidden, so leaving the Debugger does not drop its connection.
 */
export function App() {
  const page = pageFromHash(useSyncExternalStore(subscribeToHash, currentHash));
  const [visited, setVisited] = useState<ReadonlySet<AppPage>>(() => new Set([page]));
  const [livePages, setLivePages] = useState<ReadonlySet<AppPage>>(new Set());
  const palette = useCommandPalette(page);
  const sidePanel = useSidePanelState();

  if (!visited.has(page)) setVisited(new Set(visited).add(page));

  function changeLive(livePage: AppPage, isLive: boolean) {
    setLivePages((current) => {
      if (current.has(livePage) === isLive) return current;

      const next = new Set(current);
      if (isLive) next.add(livePage);
      else next.delete(livePage);
      return next;
    });
  }

  return (
    <TooltipProvider>
      <SidePanelContext value={sidePanel}>
        <div className="flex h-svh overflow-hidden">
          <ActivityBar page={page} livePages={livePages} />
          <div className="flex min-w-0 flex-1 flex-col">
            <div className="relative min-h-0 flex-1 overflow-y-auto">
              <main className="flex h-full flex-col gap-6 p-4 md:p-6">
                {APP_PAGES.filter((option) => visited.has(option)).map((option) => {
                  const Page = PAGES[option];

                  return (
                    <PageActivityContext
                      key={option}
                      value={{
                        isActive: option === page,
                        onLiveChange: (isLive) => changeLive(option, isLive),
                        onCommandsChange: (commands) => palette.commandsChanged(option, commands),
                      }}
                    >
                      <div className={option === page ? 'contents' : 'hidden'}>
                        <Suspense fallback={<PageSkeleton />}>
                          <Page />
                        </Suspense>
                      </div>
                    </PageActivityContext>
                  );
                })}
              </main>
            </div>
          </div>
        </div>
        {palette.shown !== undefined && <CommandPalette commands={palette.shown} onClose={palette.close} />}
        <Toaster position="bottom-right" />
      </SidePanelContext>
    </TooltipProvider>
  );
}
