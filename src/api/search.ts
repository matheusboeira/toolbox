import { Channel, invoke } from '@tauri-apps/api/core';
import type messages from '@/i18n/locales/pt-BR.json';

export const SEARCH_MODES = ['all', 'apps', 'documents', 'content'] as const;

export type LineHit = { line: number; text: string; ranges: [number, number][] };

export type FoundFile = { path: string; name: string; size: number; modifiedMs: number; hits: LineHit[] };

export type SearchSummary = {
  files: number;
  hits: number;
  elapsedMs: number;
  isTruncated: boolean;
  isCancelled: boolean;
};

export type SearchEvent =
  | ({ type: 'found' } & FoundFile)
  | ({ type: 'done' } & SearchSummary)
  | { type: 'failed'; code: string };

export type ContentOptions = { isCaseSensitive: boolean; isWholeWord: boolean; isRegex: boolean };

export type SearchRequest = {
  text: string;
  mode: SearchMode;
  roots: string[];
  filter: string;
  options: ContentOptions;
};

export type Preview = { type: 'text'; lines: string[]; isTruncated: boolean } | { type: 'binary' };

export type OpenerInfo = { id: string; labelKey: keyof typeof messages.openers };

/**
 * Starting another search, from anywhere, stops this one.
 */
export function startSearch(request: SearchRequest, onEvent: (event: SearchEvent) => void): Promise<void> {
  const channel = new Channel<SearchEvent>(onEvent);

  if (request.mode === 'content') {
    const query = { pattern: request.text, roots: request.roots, filter: request.filter, ...request.options };

    return invoke('search_content', { query, onEvent: channel });
  }

  return invoke('search_names', {
    query: { text: request.text, roots: request.roots, kind: request.mode, filter: request.filter },
    onEvent: channel,
  });
}

export const defaultRoots = (): Promise<string[]> => invoke('default_roots');

export const existingPaths = (paths: string[]): Promise<string[]> => invoke('existing_paths', { paths });

export const readPreview = (path: string): Promise<Preview> => invoke('read_preview', { path });

export const openersFor = (path: string): Promise<OpenerInfo[]> => invoke('openers_for', { path });

export const openWith = (id: string, path: string, line: number | undefined): Promise<void> =>
  invoke('open_with', { id, path, line: line ?? null });

export type SearchMode = (typeof SEARCH_MODES)[number];
