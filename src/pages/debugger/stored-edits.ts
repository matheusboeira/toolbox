import type { LineEdit } from './line-edit.ts';
import { decodeMappings, type Mapping } from './source-map.ts';

/**
 * A script as the server built it, kept from before the first edit: later loads get the edited one. `lines` is
 * `text` split once, since a large bundle is too big to split again on every edit.
 */
export type BuiltScript = {
  text: string;
  lines: readonly string[];
  mappings: readonly Mapping[];
  encodedMappings: string;
  mapUrl: string | undefined;
  mapText: string | undefined;
};

const STORED_VERSION = 2;

export const PART_KINDS = ['script', 'mappings', 'map'] as const;

/**
 * `part` names the files holding the built script, its mappings and its map, written once per built script: a large
 * bundle's are hundreds of megabytes, too big to write again on every edit.
 */
type StoredScript = { url: string; part: string; mapUrl?: string | undefined; hasMap: boolean };

/**
 * What a later session needs to serve the edits again and to keep editing over them.
 */
export type StoredEdits = {
  version: typeof STORED_VERSION;
  scripts: StoredScript[];
  sourceLines: [string, readonly string[]][];
  edits: LineEdit[];
};

const FNV_OFFSET = 0x811c9dc5;

const FNV_PRIME = 0x01000193;

/**
 * shortcut: a 32-bit FNV-1a hash and the URL's length name a script's parts, so two scripts could share a name;
 * use a longer hash if the edits of many pages ever pile up.
 */
export function partName(origin: string, scriptUrl: string): string {
  let hash = FNV_OFFSET;

  for (const character of `${origin} ${scriptUrl}`) {
    hash = Math.imul(hash ^ (character.codePointAt(0) ?? 0), FNV_PRIME) >>> 0;
  }
  return `${hash.toString(16).padStart(8, '0')}${scriptUrl.length.toString(16)}`;
}

export const partFile = (part: string, kind: PartKind): string => `${part}-${kind}`;

export const partTexts = (part: string, built: BuiltScript): [string, string][] => [
  [partFile(part, 'script'), built.text],
  [partFile(part, 'mappings'), built.encodedMappings],
  ...(built.mapText === undefined ? [] : [[partFile(part, 'map'), built.mapText] as [string, string]]),
];

/**
 * Only edits served in place of a known built script are kept; undefined when none is.
 */
export function storedEdits(
  edits: Iterable<LineEdit>,
  builtScripts: ReadonlyMap<string, BuiltScript>,
  builtLines: ReadonlyMap<string, readonly string[]>,
  partOf: (scriptUrl: string) => string,
): StoredEdits | undefined {
  const kept = [...edits].filter((edit) => builtScripts.has(edit.scriptUrl));
  const scriptUrls = new Set(kept.map((edit) => edit.scriptUrl));
  const sourceUrls = new Set(kept.map((edit) => edit.sourceUrl));
  if (kept.length === 0) return undefined;

  return {
    version: STORED_VERSION,
    scripts: [...scriptUrls].flatMap((url) => {
      const built = builtScripts.get(url);
      return built === undefined
        ? []
        : [{ url, part: partOf(url), mapUrl: built.mapUrl, hasMap: built.mapText !== undefined }];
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

export type BuiltParts = { text: string; encodedMappings: string; mapText: string | undefined };

export const builtScriptOf = (
  { text, encodedMappings, mapText }: BuiltParts,
  mapUrl: string | undefined,
  mappings: readonly Mapping[] = decodeMappings(encodedMappings),
): BuiltScript => ({ text, lines: text.split('\n'), mappings, encodedMappings, mapUrl, mapText });

/**
 * Reads a stored script's parts back with `read`, which takes a part file's name.
 */
export async function storedBuiltScript(
  script: StoredScript,
  read: (name: string) => Promise<string>,
): Promise<BuiltScript> {
  const [text, encodedMappings, mapText] = await Promise.all([
    read(partFile(script.part, 'script')),
    read(partFile(script.part, 'mappings')),
    script.hasMap ? read(partFile(script.part, 'map')) : undefined,
  ]);

  return builtScriptOf({ text, encodedMappings, mapText }, script.mapUrl);
}

export type PartKind = (typeof PART_KINDS)[number];
