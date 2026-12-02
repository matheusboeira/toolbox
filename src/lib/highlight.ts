export type TextPiece = { text: string; start: number; isMatch: boolean };

export type SyntaxStyle = Readonly<Record<string, string>>;

export type SyntaxToken = { content: string; style: SyntaxStyle | undefined };

export type SyntaxPiece = TextPiece & { style: SyntaxStyle | undefined };

type Ranges = readonly (readonly [number, number])[];

export function splitByRanges(text: string, ranges: Ranges): TextPiece[] {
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

export function splitTokensByRanges(tokens: readonly SyntaxToken[], ranges: Ranges): SyntaxPiece[] {
  let offset = 0;

  return tokens.flatMap((token) => {
    const tokenStart = offset;
    const local = ranges.map(([start, end]) => [Math.max(start - tokenStart, 0), end - tokenStart] as const);

    offset += token.content.length;

    return splitByRanges(token.content, local).map((piece) => ({
      ...piece,
      start: piece.start + tokenStart,
      style: token.style,
    }));
  });
}
