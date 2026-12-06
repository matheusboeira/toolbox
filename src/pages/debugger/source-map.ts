const BASE64_DIGITS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

const VLQ_SHIFT = 5;

const VLQ_CONTINUATION = 1 << VLQ_SHIFT;

const VLQ_DIGIT_MASK = VLQ_CONTINUATION - 1;

/**
 * Lines and columns count from 0, as in the source map format and the Chrome DevTools Protocol.
 */
export type Mapping = {
  generatedLine: number;
  generatedColumn: number;
  sourceIndex: number;
  originalLine: number;
  originalColumn: number;
};

export type Position = { line: number; column: number };

export type RawSourceMap = {
  sources: string[];
  sourcesContent?: (string | null)[];
  sourceRoot?: string;
  mappings: string;
};

function decodeSegment(segment: string): number[] {
  const values: number[] = [];
  let value = 0;
  let shift = 0;

  for (const char of segment) {
    const digit = BASE64_DIGITS.indexOf(char);

    value += (digit & VLQ_DIGIT_MASK) << shift;
    shift += VLQ_SHIFT;

    if ((digit & VLQ_CONTINUATION) === 0) {
      values.push(value & 1 ? -(value >>> 1) : value >>> 1);
      value = 0;
      shift = 0;
    }
  }

  return values;
}

/**
 * Every field but the generated column is relative to the previous segment, across lines.
 */
export function decodeMappings(mappings: string): Mapping[] {
  const decoded: Mapping[] = [];
  const last = { sourceIndex: 0, originalLine: 0, originalColumn: 0 };

  mappings.split(';').forEach((line, generatedLine) => {
    let generatedColumn = 0;

    for (const segment of line.split(',')) {
      const [column = 0, source, originalLine = 0, originalColumn = 0] = decodeSegment(segment);

      generatedColumn += column;
      if (source === undefined) continue;

      last.sourceIndex += source;
      last.originalLine += originalLine;
      last.originalColumn += originalColumn;
      decoded.push({ generatedLine, generatedColumn, ...last });
    }
  });

  return decoded;
}

function encodeValue(value: number): string {
  let rest = value < 0 ? (-value << 1) | 1 : value << 1;
  let encoded = '';

  do {
    const digit = rest & VLQ_DIGIT_MASK;
    rest >>>= VLQ_SHIFT;
    encoded += BASE64_DIGITS[rest > 0 ? digit | VLQ_CONTINUATION : digit];
  } while (rest > 0);
  return encoded;
}

/**
 * The inverse of `decodeMappings`; names are not kept.
 */
export function encodeMappings(mappings: readonly Mapping[]): string {
  const sorted = [...mappings].sort(
    (one, other) => one.generatedLine - other.generatedLine || one.generatedColumn - other.generatedColumn,
  );
  const pieces: string[] = [];
  const last = { generatedLine: 0, generatedColumn: 0, sourceIndex: 0, originalLine: 0, originalColumn: 0 };

  for (const [index, mapping] of sorted.entries()) {
    const isSameLine = mapping.generatedLine === last.generatedLine;
    const separator = isSameLine ? (index === 0 ? '' : ',') : ';'.repeat(mapping.generatedLine - last.generatedLine);

    pieces.push(
      separator +
        encodeValue(mapping.generatedColumn - (isSameLine ? last.generatedColumn : 0)) +
        encodeValue(mapping.sourceIndex - last.sourceIndex) +
        encodeValue(mapping.originalLine - last.originalLine) +
        encodeValue(mapping.originalColumn - last.originalColumn),
    );
    Object.assign(last, mapping);
  }
  return pieces.join('');
}

/**
 * The mapping the generated position falls in: the last one starting at or before it on its line.
 */
export function originalPosition(mappings: readonly Mapping[], generated: Position): Mapping | undefined {
  const onLine = mappings.filter((mapping) => mapping.generatedLine === generated.line);
  const before = onLine.filter((mapping) => mapping.generatedColumn <= generated.column);

  return before.at(-1) ?? onLine[0];
}

/**
 * Where a breakpoint on an original line lands: that line's first generated code, or the next line that has any.
 */
export function generatedPosition(
  mappings: readonly Mapping[],
  sourceIndex: number,
  originalLine: number,
): Mapping | undefined {
  const candidates = mappings.filter(
    (mapping) => mapping.sourceIndex === sourceIndex && mapping.originalLine >= originalLine,
  );
  const nearestLine = Math.min(...candidates.map((mapping) => mapping.originalLine));

  return candidates
    .filter((mapping) => mapping.originalLine === nearestLine)
    .sort((left, right) => left.generatedLine - right.generatedLine || left.generatedColumn - right.generatedColumn)[0];
}

/**
 * shortcut: no index maps (`sections`), which Vite and the Angular CLI do not emit; add them if a bundler needs it.
 */
export function parseSourceMap(text: string): RawSourceMap | undefined {
  const parsed: unknown = JSON.parse(text);

  if (typeof parsed !== 'object' || parsed === null || !('mappings' in parsed) || !('sources' in parsed)) {
    return undefined;
  }

  return parsed as RawSourceMap;
}

/**
 * Inline maps arrive as base64 `data:` URLs, whose bytes are UTF-8.
 */
export function inlineSourceMap(url: string): string | undefined {
  const match = /^data:application\/json[^,]*;base64,(.*)$/.exec(url);

  if (match?.[1] === undefined) return undefined;

  const bytes = Uint8Array.from(atob(match[1]), (char) => char.charCodeAt(0));

  return new TextDecoder().decode(bytes);
}

export function resolveSource(source: string, sourceRoot: string | undefined, scriptUrl: string): string {
  const root = sourceRoot ?? '';
  const separator = root === '' || root.endsWith('/') ? '' : '/';
  try {
    return new URL(`${root}${separator}${source}`, scriptUrl).href;
  } catch (error) {
    if (error instanceof TypeError) return source;
    throw error;
  }
}
