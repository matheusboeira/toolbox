import { Braces, ClipboardList, type LucideIcon, Network, Search } from 'lucide-react';

export const APP_PAGES = ['search', 'clipboard', 'ports', 'json'] as const;

export const PAGE_METAS: Readonly<
  Record<AppPage, { readonly title: string; readonly icon: LucideIcon; readonly plan?: string }>
> = {
  search: { title: 'Search', icon: Search },
  clipboard: {
    title: 'Clipboard history',
    icon: ClipboardList,
    plan: 'Everything you copied, searchable, with pinned snippets.',
  },
  ports: {
    title: 'Ports & processes',
    icon: Network,
    plan: 'Which process holds which port, and ending it in one click.',
  },
  json: { title: 'JSON & Base64', icon: Braces, plan: 'Format, validate and convert JSON, Base64 and JWTs.' },
};

const isAppPage = (value: string): value is AppPage => APP_PAGES.some((page) => page === value);

export function pageFromHash(hash: string): AppPage {
  const name = hash.replace(/^#/, '');

  return isAppPage(name) ? name : 'search';
}

export type AppPage = (typeof APP_PAGES)[number];
