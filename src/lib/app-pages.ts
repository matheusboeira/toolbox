import { Binary, Braces, Bug, GitCompareArrows, type LucideIcon, Network, Search } from 'lucide-react';

export const APP_PAGES = ['debugger', 'search', 'json', 'decoder', 'ports', 'compare'] as const;

export const PAGE_ICONS: Readonly<Record<AppPage, LucideIcon>> = {
  search: Search,
  debugger: Bug,
  json: Braces,
  decoder: Binary,
  ports: Network,
  compare: GitCompareArrows,
};

const isAppPage = (value: string): value is AppPage => APP_PAGES.some((page) => page === value);

const SHORTCUT_PAGE_COUNT = 9;

export function pageShortcut(page: AppPage): string | undefined {
  const index = APP_PAGES.indexOf(page);

  return index < SHORTCUT_PAGE_COUNT ? `Ctrl+${index + 1}` : undefined;
}

/**
 * Ctrl and a digit open the page in that place of the picker.
 */
export function shortcutPage({ ctrlKey, shiftKey, altKey, key }: ShortcutKeys): AppPage | undefined {
  if (!ctrlKey || shiftKey || altKey) return undefined;

  const index = Number(key) - 1;

  return index >= 0 && index < SHORTCUT_PAGE_COUNT ? APP_PAGES[index] : undefined;
}

export function pageFromHash(hash: string): AppPage {
  const name = hash.replace(/^#/, '');

  return isAppPage(name) ? name : 'debugger';
}

export type AppPage = (typeof APP_PAGES)[number];

type ShortcutKeys = Pick<KeyboardEvent, 'ctrlKey' | 'shiftKey' | 'altKey' | 'key'>;
