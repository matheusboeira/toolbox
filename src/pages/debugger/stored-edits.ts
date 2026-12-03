import type { LineEdit } from './line-edit.ts';
import { decodeMappings, encodeMappings, type Mapping } from './source-map.ts';

/**
 * A script as the server built it, kept from before the first edit: later loads get the edited one.
 */
export type BuiltScript = {
  text: string;
  mappings: readonly Mapping[];
  mapUrl: string | undefined;
  mapText: string | undefined;
};

const STORED_VERSION = 1;

type StoredScript = {
  url: string;
  text: string;
  mappings: string;
  mapUrl?: string | undefined;
  mapText?: string | undefined;
};

/**
 * What a later session needs to serve the edits again and to keep editing over them.
 */
export type StoredEdits = {
  version: typeof STORED_VERSION;
  scripts: StoredScript[];
  sourceLines: [string, readonly string[]][];
  edits: LineEdit[];
};

/**
 * Only edits served in place of a known built script are kept; undefined when none is.
 */
export function storedEdits(
  edits: Iterable<LineEdit>,
  builtScripts: ReadonlyMap<string, BuiltScript>,
  builtLines: ReadonlyMap<string, readonly string[]>,
): StoredEdits | undefined {
  const kept = [...edits].filter((edit) => builtScripts.has(edit.scriptUrl));
  const scriptUrls = new Set(kept.map((edit) => edit.scriptUrl));
  const sourceUrls = new Set(kept.map((edit) => edit.sourceUrl));
  if (kept.length === 0) return undefined;

  return {
    version: STORED_VERSION,
    scripts: [...scriptUrls].flatMap((url) => {
      const built = builtScripts.get(url);
      return built === undefined ? [] : [{ url, ...built, mappings: encodeMappings(built.mappings) }];
    }),
    sourceLines: [...builtLines].filter(([url]) => sourceUrls.has(url)),
    edits: kept,
  };
}

/**
 * Anything but the current version, from an older Toolbox or a damaged file, is left alone.
 */
export function parsedStoredEdits(text: string): StoredEdits | undefined {
  const parsed: unknown = JSON.parse(text);
  const isCurrent =
    typeof parsed === 'object' && parsed !== null && 'version' in parsed && parsed.version === STORED_VERSION;

  return isCurrent ? (parsed as StoredEdits) : undefined;
}

export const builtScriptOf = (script: StoredScript): BuiltScript => ({
  text: script.text,
  mappings: decodeMappings(script.mappings),
  mapUrl: script.mapUrl,
  mapText: script.mapText,
});
