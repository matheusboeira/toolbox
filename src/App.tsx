import { type ComponentType, type LazyExoticComponent, lazy, Suspense, useState, useSyncExternalStore } from 'react';
import { AppSidebar } from '@/components/AppSidebar.tsx';
import { ComingSoon } from '@/components/ComingSoon.tsx';
import { PageHeader } from '@/components/PageHeader.tsx';
import { PageSkeleton } from '@/components/PageSkeleton.tsx';
import { PageActivityContext } from '@/components/page-activity.ts';
import { Toaster } from '@/components/ui/sonner.tsx';
import { TooltipProvider } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, isUpcomingPage, pageFromHash } from '@/lib/app-pages.ts';

const BUILT_PAGES: Partial<Record<AppPage, LazyExoticComponent<ComponentType>>> = {
  search: lazy(() => import('./pages/search/SearchPage.tsx')),
  debugger: lazy(() => import('./pages/debugger/DebuggerPage.tsx')),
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
  const { t } = useTranslation();
  const page = pageFromHash(useSyncExternalStore(subscribeToHash, currentHash));
  const [visited, setVisited] = useState<ReadonlySet<AppPage>>(() => new Set([page]));
  const [livePages, setLivePages] = useState<ReadonlySet<AppPage>>(new Set());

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
      <div className="flex h-svh overflow-hidden">
        <AppSidebar page={page} livePages={livePages} />
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="relative min-h-0 flex-1 overflow-y-auto">
            <main className="flex h-full flex-col gap-6 p-4 md:p-6">
              {APP_PAGES.filter((option) => visited.has(option)).map((option) => {
                const BuiltPage = BUILT_PAGES[option];
                if (BuiltPage === undefined) return null;

                return (
                  <PageActivityContext
                    key={option}
                    value={{ isActive: option === page, onLiveChange: (isLive) => changeLive(option, isLive) }}
                  >
                    <div className={option === page ? 'contents' : 'hidden'}>
                      <Suspense fallback={<PageSkeleton />}>
                        <BuiltPage />
                      </Suspense>
                    </div>
                  </PageActivityContext>
                );
              })}
              {isUpcomingPage(page) && (
                <>
                  <PageHeader
                    eyebrow={t('app.utility')}
                    title={t(`pages.${page}.title`)}
                    description={t(`pages.${page}.description`)}
                  />
                  <ComingSoon page={page} />
                </>
              )}
            </main>
          </div>
        </div>
      </div>
      <Toaster position="bottom-right" />
    </TooltipProvider>
  );
}
