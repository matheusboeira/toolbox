import type { Tab } from './useDebugger.ts';

const LOCAL_HOSTS = ['localhost', '127.0.0.1', '[::1]'];

export function originOf(url: string): string | undefined {
  return URL.parse(url)?.origin;
}

const isLocal = (url: string): boolean => LOCAL_HOSTS.includes(URL.parse(url)?.hostname ?? '');

/**
 * Among the tabs of a local dev server, the one at the origin debugged last, else the first.
 */
export function localTab(tabs: readonly Tab[], lastOrigin: string | undefined): Tab | undefined {
  const local = tabs.filter((tab) => isLocal(tab.url));

  return local.find((tab) => originOf(tab.url) === lastOrigin) ?? local[0];
}
