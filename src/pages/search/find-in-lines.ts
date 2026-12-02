export const MAX_FIND_MATCHES = 10_000;

/**
 * `line` counts from 0; `start` and `end` are offsets in that line.
 */
export type LineMatch = { line: number; start: number; end: number };

export function findInLines(lines: readonly string[], query: string): LineMatch[] {
  const wanted = query.toLowerCase();
  const matches: LineMatch[] = [];
  if (wanted === '') return matches;

  for (const [line, text] of lines.entries()) {
    const lower = text.toLowerCase();
    let start = lower.indexOf(wanted);

    while (start !== -1 && matches.length < MAX_FIND_MATCHES) {
      matches.push({ line, start, end: start + wanted.length });
      start = lower.indexOf(wanted, start + wanted.length);
    }
  }

  return matches;
}

export function rangesByLine(matches: readonly LineMatch[]): Map<number, [number, number][]> {
  const byLine = new Map<number, [number, number][]>();

  for (const { line, start, end } of matches) {
    byLine.set(line, [...(byLine.get(line) ?? []), [start, end]]);
  }

  return byLine;
}
