/**
 * `ranges` are the matched characters, end exclusive. A higher `score` is a better match.
 */
export type FuzzyMatch = { score: number; ranges: [number, number][] };

const CONTIGUOUS_BONUS = 100;

const WORD_START_BONUS = 10;

const WORD_SEPARATORS = new Set([' ', '/', '\\', '.', '_', '-']);

function isWordStart(text: string, index: number): boolean {
  const before = text[index - 1];
  const char = text[index] ?? '';

  return (
    before === undefined ||
    WORD_SEPARATORS.has(before) ||
    (char !== char.toLowerCase() && before === before.toLowerCase())
  );
}

/**
 * Each character keeps its place, so positions in the folded text are positions in the original: "ç" folds to "c"
 * alone, without the accent NFD would put after it.
 */
const folded = (text: string): string =>
  text.replace(/[\u0080-\uffff]/g, (char) => char.normalize('NFD')[0] ?? char).toLowerCase();

function rangesOf(positions: readonly number[]): [number, number][] {
  const ranges: [number, number][] = [];

  for (const position of positions) {
    const last = ranges.at(-1);
    if (last !== undefined && last[1] === position) last[1] = position + 1;
    else ranges.push([position, position + 1]);
  }
  return ranges;
}

function scatteredPositions(needle: string, haystack: string): number[] | undefined {
  const positions: number[] = [];
  let from = 0;

  for (const char of needle) {
    const found = haystack.indexOf(char, from);
    if (found < 0) return undefined;

    positions.push(found);
    from = found + 1;
  }
  return positions;
}

/**
 * The typed characters must appear in order. A run of them together wins over scattered ones, and characters that
 * start a word (after a slash, a dot, a capital) count more, so "uau" finds `useAuth.ts` before `queue.ts`. Accents
 * and case are ignored, so "codigo" finds "Código".
 */
export function fuzzyMatch(query: string, text: string): FuzzyMatch | undefined {
  const needle = folded(query.replaceAll(' ', ''));
  if (needle === '') return { score: 0, ranges: [] };

  const haystack = folded(text);
  const at = haystack.indexOf(needle);
  if (at >= 0) {
    const bonus = CONTIGUOUS_BONUS + (isWordStart(text, at) ? WORD_START_BONUS : 0);
    return { score: bonus - at / text.length, ranges: [[at, at + needle.length]] };
  }

  const positions = scatteredPositions(needle, haystack);
  if (positions === undefined) return undefined;

  const wordStarts = positions.filter((position) => isWordStart(text, position)).length;
  const spread = (positions.at(-1) ?? 0) - (positions[0] ?? 0);
  return { score: wordStarts * WORD_START_BONUS - spread / text.length, ranges: rangesOf(positions) };
}
