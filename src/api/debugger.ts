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

export type Browser = (typeof BROWSERS)[number];
