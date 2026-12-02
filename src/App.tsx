import { type ComponentType, type LazyExoticComponent, lazy, Suspense, useSyncExternalStore } from 'react';
import { AppSidebar } from '@/components/AppSidebar.tsx';
import { ComingSoon } from '@/components/ComingSoon.tsx';
import { PageHeader } from '@/components/PageHeader.tsx';
import { TopBar } from '@/components/TopBar.tsx';
import { Toaster } from '@/components/ui/sonner.tsx';
import { TooltipProvider } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type AppPage, PAGE_METAS, pageFromHash } from '@/lib/app-pages.ts';

const BUILT_PAGES: Partial<Record<AppPage, LazyExoticComponent<ComponentType>>> = {
  search: lazy(() => import('./pages/search/SearchPage.tsx')),
  debugger: lazy(() => import('./pages/debugger/DebuggerPage.tsx')),
};

function subscribeToHash(onChange: () => void): () => void {
  window.addEventListener('hashchange', onChange);

  return () => window.removeEventListener('hashchange', onChange);
}

const currentHash = (): string => window.location.hash;

export function App() {
  const { t } = useTranslation();
  const page = pageFromHash(useSyncExternalStore(subscribeToHash, currentHash));
  const BuiltPage = BUILT_PAGES[page];

  return (
    <TooltipProvider>
      <div className="flex h-svh overflow-hidden">
        <AppSidebar page={page} />
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar page={page} />
          <div className="relative min-h-0 flex-1 overflow-y-auto">
            <main className="flex h-full flex-col gap-6 p-4 md:p-6">
              {PAGE_METAS[page].isBuilt && BuiltPage !== undefined ? (
                <Suspense>
                  <BuiltPage />
                </Suspense>
              ) : (
                <>
                  <PageHeader
                    eyebrow={t('app.utility')}
                    title={t(`pages.${page}.title`)}
                    description={t(`pages.${page}.description`)}
                  />
                  <ComingSoon plan={t(`pages.${page}.description`)} />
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
