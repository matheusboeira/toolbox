import { Channel, invoke } from '@tauri-apps/api/core';

export const BROWSERS = ['edge', 'chrome'] as const;

/**
 * `dedicated` is a browser the app starts on a profile of its own, which connects without asking; `main` is the
 * user's own browser, which asks to allow each connection.
 */
export const PROFILES = ['dedicated', 'main'] as const;

export type BrowserEvent = { type: 'message'; text: string } | { type: 'closed' };

/**
 * Resolves once the browser accepted the connection, which waits for the user to allow it there.
 */
export function connectBrowser(
  browser: Browser,
  profile: Profile,
  onEvent: (event: BrowserEvent) => void,
): Promise<void> {
  return invoke('debugger_connect', { browser, profile, onEvent: new Channel<BrowserEvent>(onEvent) });
}

/**
 * Resolves once the browser on the app's own profile is running and can be connected to; `url` opens with it.
 */
export const launchBrowser = (browser: Browser, url: string | undefined): Promise<void> =>
  invoke('debugger_launch', { browser, url });

export const sendToBrowser = (text: string): Promise<void> => invoke('debugger_send', { text });

export const disconnectBrowser = (): Promise<void> => invoke('debugger_disconnect');

/**
 * `line` counts from 0; `expected` is what the line must still say on disk, or nothing is written.
 */
export type LineChange = { line: number; expected: string; text: string | null };

/**
 * Resolves to the path written.
 */
export const saveSourceLines = (root: string, relative: string, changes: readonly LineChange[]): Promise<string> =>
  invoke('save_source_lines', { root, relative, changes });

/**
 * The debugger's edits kept for a page origin, as JSON; null when none are kept.
 */
export const readStoredEdits = (origin: string): Promise<string | null> => invoke('read_stored_edits', { origin });

export const writeStoredEdits = (origin: string, text: string | null): Promise<void> =>
  invoke('write_stored_edits', { origin, text });

export type Browser = (typeof BROWSERS)[number];

export type Profile = (typeof PROFILES)[number];
