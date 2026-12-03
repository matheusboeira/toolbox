import { Braces, Bug, type LucideIcon, Search } from 'lucide-react';

export const APP_PAGES = ['debugger', 'search', 'json'] as const;

export const PAGE_ICONS: Readonly<Record<AppPage, LucideIcon>> = {
  search: Search,
  debugger: Bug,
  json: Braces,
};

const isAppPage = (value: string): value is AppPage => APP_PAGES.some((page) => page === value);

export function pageFromHash(hash: string): AppPage {
  const name = hash.replace(/^#/, '');

  return isAppPage(name) ? name : 'debugger';
}

export type AppPage = (typeof APP_PAGES)[number];
