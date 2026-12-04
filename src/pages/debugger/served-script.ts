import { type GeneratedRegion, type LineEdit, regionText } from './line-edit.ts';
import { base64Of, textOfBase64 } from './script-overrides.ts';
import { encodeMappings, type Mapping } from './source-map.ts';

const INLINE_MAP = /(\/\/[#@] sourceMappingURL=data:application\/json;(?:charset=utf-8;)?base64,)([A-Za-z0-9+/=]+)/;

const indentationOf = (line: string): number => /^\s*/.exec(line)?.[0].length ?? 0;

/**
 * The region's code as served: the edit with the compiler's semicolon kept, padded with blank lines to the region's
 * line count when shorter.
 */
function servedLines(lines: readonly string[], region: GeneratedRegion, text: string): string[] {
  const current = regionText(lines, region);
  const needsSemicolon = current.trimEnd().endsWith(';') && !text.trimEnd().endsWith(';');
  const inserted = `${text.trim()}${needsSemicolon ? ';' : ''}`.split('\n');
  const regionLineCount = region.endLine - region.startLine + 1;

  return [...inserted, ...Array<string>(Math.max(0, regionLineCount - inserted.length)).fill('')];
}

const isInside = (mapping: Mapping, region: GeneratedRegion): boolean =>
  (mapping.generatedLine > region.startLine ||
    (mapping.generatedLine === region.startLine && mapping.generatedColumn >= region.startColumn)) &&
  (mapping.generatedLine < region.endLine ||
    (mapping.generatedLine === region.endLine && mapping.generatedColumn < region.endColumn));

/**
 * Each served line of the edit maps to its row of the original, as the code view lays the edit over it: added
 * lines go to the last row. Code after the region moves with it.
 */
function editedMappings(mappings: readonly Mapping[], edit: LineEdit, served: readonly string[]): Mapping[] {
  const { region } = edit;
  const sourceIndex = mappings.find((mapping) => isInside(mapping, region))?.sourceIndex;
  const addedLines = served.length - (region.endLine - region.startLine + 1);
  const afterColumn = (served.length === 1 ? region.startColumn : 0) + (served.at(-1)?.length ?? 0);
  const typedLines = edit.text.split('\n');
  const trimmedRows = (/^\s*/.exec(edit.text)?.[0].match(/\n/g) ?? []).length;
  const moved = mappings
    .filter((mapping) => !isInside(mapping, region))
    .map((mapping) => {
      const isOnEndLine = mapping.generatedLine === region.endLine;
      const isAfter =
        mapping.generatedLine > region.endLine || (isOnEndLine && mapping.generatedColumn >= region.endColumn);
      if (!isAfter) return mapping;
      return {
        ...mapping,
        generatedLine: mapping.generatedLine + addedLines,
        generatedColumn: mapping.generatedColumn + (isOnEndLine ? afterColumn - region.endColumn : 0),
      };
    });
  const added = served.flatMap((line, index) => {
    const row = index + trimmedRows;
    if (sourceIndex === undefined || line.trim() === '') return [];
    return [
      {
        generatedLine: region.startLine + index,
        generatedColumn: index === 0 ? region.startColumn : indentationOf(line),
        sourceIndex,
        originalLine: edit.firstLine + Math.min(row, edit.compiledLines.length - 1),
        originalColumn: indentationOf(typedLines[row] ?? ''),
      },
    ];
  });

  return [...moved, ...added];
}

function replaceRegion(lines: string[], region: GeneratedRegion, served: readonly string[]) {
  const before = (lines[region.startLine] ?? '').slice(0, region.startColumn);
  const after = (lines[region.endLine] ?? '').slice(region.endColumn);
  const lastIndex = served.length - 1;

  lines.splice(
    region.startLine,
    region.endLine - region.startLine + 1,
    ...served.map((line, index) => `${index === 0 ? before : ''}${line}${index === lastIndex ? after : ''}`),
  );
}

/**
 * Only a key can hold `"mappings"` between bare quotes: inside a JSON string they are escaped. Swapped as text, since
 * parsing a large bundle's map, with every source in it, costs more memory than the page has.
 */
const MAPPINGS_FIELD = /("mappings"\s*:\s*")[^"]*"/;

export const mapWithMappings = (mapText: string, mappings: string): string =>
  mapText.replace(MAPPINGS_FIELD, (_, opening: string) => `${opening}${mappings}"`);

/**
 * The script as built with every edit of it in place, and its mappings moved along; a map inline in the script is
 * rewritten here, an external one takes `mappings`.
 */
export function servedScript(
  builtLines: readonly string[],
  builtMappings: readonly Mapping[],
  edits: readonly LineEdit[],
) {
  const lines = [...builtLines];
  const bottomUp = [...edits].sort(
    (one, other) => other.region.startLine - one.region.startLine || other.region.startColumn - one.region.startColumn,
  );
  let mappings = builtMappings;

  for (const edit of bottomUp) {
    const served = servedLines(lines, edit.region, edit.text);
    mappings = editedMappings(mappings, edit, served);
    replaceRegion(lines, edit.region, served);
  }
  const encoded = encodeMappings(mappings);
  const text = lines
    .join('\n')
    .replace(
      INLINE_MAP,
      (_, prefix: string, base64: string) => `${prefix}${base64Of(mapWithMappings(textOfBase64(base64), encoded))}`,
    );

  return { text, mappings: encoded };
}
