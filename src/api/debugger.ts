import { Channel, invoke } from '@tauri-apps/api/core';

export const BROWSERS = ['edge', 'chrome'] as const;

/**
 * `dedicated` is a browser the app starts on a profile of its own, which connects without asking; `main` is the
 * user's own browser, which asks to allow each connection.
 */
export const PROFILES = ['dedicated', 'main'] as const;

export type BrowserEvent = { type: 'message'; text: string } | { type: 'closed' };

/**
 * Resolves once the browser accepted the connection, which waits for the user to allow it there. A `dedicated`
 * browser the app starts opens `url`, and quits when the connection closes.
 */
export function connectBrowser(
  browser: Browser,
  profile: Profile,
  url: string | undefined,
  onEvent: (event: BrowserEvent) => void,
): Promise<void> {
  return invoke('debugger_connect', { browser, profile, url, onEvent: new Channel<BrowserEvent>(onEvent) });
}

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

export const readStoredPart = async (name: string): Promise<string> =>
  new TextDecoder().decode(await invoke<ArrayBuffer>('read_stored_part', { name }));

/**
 * Sent as raw bytes, not JSON, since a part can be hundreds of megabytes.
 */
export const writeStoredPart = (name: string, text: string): Promise<void> =>
  invoke('write_stored_part', new TextEncoder().encode(text), { headers: { 'x-stored-part': name } });

export const removeStoredPart = (name: string): Promise<void> => invoke('remove_stored_part', { name });

export type Browser = (typeof BROWSERS)[number];

export type Profile = (typeof PROFILES)[number];
