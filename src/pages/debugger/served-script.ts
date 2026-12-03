import { type GeneratedRegion, type LineEdit, regionText } from './line-edit.ts';
import { base64Of } from './script-overrides.ts';

/**
 * Generated lines an edit added below `afterLine`, a line of the script as built.
 */
export type LineInsertion = { afterLine: number; count: number };

const INLINE_MAP = /(\/\/[#@] sourceMappingURL=data:application\/json;(?:charset=utf-8;)?base64,)([A-Za-z0-9+/=]+)/;

/**
 * A shorter edit keeps the region's line count with blank lines, so only longer ones move the code below.
 */
function replaceRegion(lines: string[], region: GeneratedRegion, text: string): number {
  const current = regionText(lines.join('\n'), region);
  const needsSemicolon = current.trimEnd().endsWith(';') && !text.trimEnd().endsWith(';');
  const inserted = `${text.trim()}${needsSemicolon ? ';' : ''}`.split('\n');
  const regionLineCount = region.endLine - region.startLine + 1;
  const padded = [...inserted, ...Array<string>(Math.max(0, regionLineCount - inserted.length)).fill('')];
  const before = (lines[region.startLine] ?? '').slice(0, region.startColumn);
  const after = (lines[region.endLine] ?? '').slice(region.endColumn);
  const lastIndex = padded.length - 1;

  lines.splice(
    region.startLine,
    regionLineCount,
    ...padded.map((line, index) => `${index === 0 ? before : ''}${line}${index === lastIndex ? after : ''}`),
  );
  return Math.max(0, inserted.length - regionLineCount);
}

/**
 * Empty generated lines carry no mappings, and the mappings encode positions relative to the previous one, so the
 * code below moves down without re-encoding anything.
 */
export function withInsertedLines(mappings: string, insertions: readonly LineInsertion[]): string {
  const lines = mappings.split(';');
  const bottomUp = [...insertions].sort((one, other) => other.afterLine - one.afterLine);

  for (const { afterLine, count } of bottomUp) lines.splice(afterLine + 1, 0, ...Array<string>(count).fill(''));
  return lines.join(';');
}

export function mapWithInsertedLines(mapText: string, insertions: readonly LineInsertion[]): string {
  const map = JSON.parse(mapText) as { mappings: string };

  return JSON.stringify({ ...map, mappings: withInsertedLines(map.mappings, insertions) });
}

const textOfBase64 = (base64: string): string =>
  new TextDecoder().decode(Uint8Array.from(atob(base64), (character) => character.charCodeAt(0)));

/**
 * The script as built with every edit of it in place; a map inline in the script is moved along, an external one
 * needs `insertions`.
 */
export function servedScript(built: string, edits: readonly LineEdit[]) {
  const lines = built.split('\n');
  const bottomUp = [...edits].sort(
    (one, other) => other.region.startLine - one.region.startLine || other.region.startColumn - one.region.startColumn,
  );
  const insertions = bottomUp.flatMap((edit) => {
    const count = replaceRegion(lines, edit.region, edit.text);
    return count > 0 ? [{ afterLine: edit.region.endLine, count }] : [];
  });
  const text = lines
    .join('\n')
    .replace(INLINE_MAP, (_, prefix: string, base64: string) =>
      insertions.length === 0
        ? `${prefix}${base64}`
        : `${prefix}${base64Of(mapWithInsertedLines(textOfBase64(base64), insertions))}`,
    );

  return { text, insertions };
}
