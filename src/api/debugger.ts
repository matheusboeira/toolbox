import { Channel, invoke } from '@tauri-apps/api/core';

export const BROWSERS = ['edge', 'chrome'] as const;

export type BrowserEvent = { type: 'message'; text: string } | { type: 'closed' };

/**
 * Resolves once the browser accepted the connection, which waits for the user to allow it there.
 */
export function connectBrowser(browser: Browser, onEvent: (event: BrowserEvent) => void): Promise<void> {
  return invoke('debugger_connect', { browser, onEvent: new Channel<BrowserEvent>(onEvent) });
}

export const sendToBrowser = (text: string): Promise<void> => invoke('debugger_send', { text });

export const disconnectBrowser = (): Promise<void> => invoke('debugger_disconnect');

/**
 * `line` counts from 0; `expected` is what the line must still say on disk, or nothing is written.
 */
export type LineChange = { line: number; expected: string; text: string };

/**
 * Resolves to the path written.
 */
export const saveSourceLines = (root: string, relative: string, changes: readonly LineChange[]): Promise<string> =>
  invoke('save_source_lines', { root, relative, changes });

export type Browser = (typeof BROWSERS)[number];
