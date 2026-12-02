import { lazy, Suspense, useSyncExternalStore } from 'react';
import { AppSidebar } from '@/components/AppSidebar.tsx';
import { ComingSoon } from '@/components/ComingSoon.tsx';
import { PageHeader } from '@/components/PageHeader.tsx';
import { TopBar } from '@/components/TopBar.tsx';
import { Toaster } from '@/components/ui/sonner.tsx';
import { TooltipProvider } from '@/components/ui/tooltip.tsx';
import { PAGE_METAS, pageFromHash } from '@/lib/app-pages.ts';

const SearchPage = lazy(() => import('./pages/search/SearchPage.tsx'));

function subscribeToHash(onChange: () => void): () => void {
  window.addEventListener('hashchange', onChange);

  return () => window.removeEventListener('hashchange', onChange);
}

const currentHash = (): string => window.location.hash;

export function App() {
  const page = pageFromHash(useSyncExternalStore(subscribeToHash, currentHash));
  const { title, plan } = PAGE_METAS[page];

  return (
    <TooltipProvider>
      <div className="flex h-svh overflow-hidden">
        <AppSidebar page={page} />
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar page={page} />
          <div className="relative min-h-0 flex-1 overflow-y-auto">
            <main className="mx-auto flex h-full max-w-7xl flex-col gap-6 p-4 md:p-6">
              {plan === undefined ? (
                <Suspense>
                  <SearchPage />
                </Suspense>
              ) : (
                <>
                  <PageHeader eyebrow="Utility" title={title} description={plan} />
                  <ComingSoon plan={plan} />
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
