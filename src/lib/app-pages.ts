import { Braces, Bug, ClipboardList, type LucideIcon, Network, Search } from 'lucide-react';

export const APP_PAGES = ['debugger', 'search', 'clipboard', 'ports', 'json'] as const;

export const PAGE_METAS: Readonly<Record<AppPage, { readonly icon: LucideIcon; readonly isBuilt: boolean }>> = {
  search: { icon: Search, isBuilt: true },
  debugger: { icon: Bug, isBuilt: true },
  clipboard: { icon: ClipboardList, isBuilt: false },
  ports: { icon: Network, isBuilt: false },
  json: { icon: Braces, isBuilt: false },
};

export const isUpcomingPage = (page: AppPage): page is UpcomingPage => !PAGE_METAS[page].isBuilt;

const isAppPage = (value: string): value is AppPage => APP_PAGES.some((page) => page === value);

export function pageFromHash(hash: string): AppPage {
  const name = hash.replace(/^#/, '');

  return isAppPage(name) ? name : 'debugger';
}

export type AppPage = (typeof APP_PAGES)[number];
export type UpcomingPage = Exclude<AppPage, 'search' | 'debugger'>;
