export type TextPiece = { text: string; start: number; isMatch: boolean };

export function splitByRanges(text: string, ranges: readonly (readonly [number, number])[]): TextPiece[] {
  const pieces: TextPiece[] = [];
  let cursor = 0;

  for (const [start, end] of ranges) {
    const from = Math.max(start, cursor);
    const to = Math.min(end, text.length);
    if (to <= from) continue;

    if (from > cursor) pieces.push({ text: text.slice(cursor, from), start: cursor, isMatch: false });
    pieces.push({ text: text.slice(from, to), start: from, isMatch: true });
    cursor = to;
  }

  if (cursor < text.length) pieces.push({ text: text.slice(cursor), start: cursor, isMatch: false });

  return pieces;
}
