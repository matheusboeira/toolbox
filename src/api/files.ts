import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';

export type FileKind = { name: string; extensions: string[] };

export const readTextFile = (path: string): Promise<string> => invoke('read_text_file', { path });

export const writeTextFile = (path: string, text: string): Promise<void> => invoke('write_text_file', { path, text });

/**
 * The path written, or undefined when the user closed the dialog.
 */
export async function saveTextAs(defaultPath: string, kind: FileKind, text: string): Promise<string | undefined> {
  const path = await save({ defaultPath, filters: [kind] });
  if (path === null) return undefined;

  await writeTextFile(path, text);
  return path;
}

/**
 * The text of the file picked, or undefined when the user closed the dialog.
 */
export async function openText(kind: FileKind): Promise<string | undefined> {
  const path = await open({ multiple: false, directory: false, filters: [kind] });

  return path === null ? undefined : readTextFile(path);
}
