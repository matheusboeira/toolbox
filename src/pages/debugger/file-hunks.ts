import { type LineEdit, type LineRange, rangeOf } from './line-edit.ts';

/**
 * Past this many line pairs, the changed middle of a file is one stretch instead of a line-by-line comparison.
 */
const MAX_DIFF_CELLS = 2_000_000;

const HAS_NO_CODE = /^\s*(?:(?:\/\/|\/\*|\*).*)?$/;

/**
 * `*End` is exclusive. Lines outside hunks are the same in both texts.
 */
type Hunk = { builtFirst: number; builtEnd: number; typedFirst: number; typedEnd: number };

export type FileHunk = { range: LineRange; text: string };

type Growth = -1 | 0 | 1;

function commonLengths(built: readonly string[], typed: readonly string[]) {
  const width = typed.length + 1;
  const table = new Int32Array((built.length + 1) * width);
  const at = (builtIndex: number, typedIndex: number) => table[builtIndex * width + typedIndex] ?? 0;

  for (let builtIndex = built.length - 1; builtIndex >= 0; builtIndex -= 1) {
    for (let typedIndex = typed.length - 1; typedIndex >= 0; typedIndex -= 1) {
      table[builtIndex * width + typedIndex] =
        built[builtIndex] === typed[typedIndex]
          ? at(builtIndex + 1, typedIndex + 1) + 1
          : Math.max(at(builtIndex + 1, typedIndex), at(builtIndex, typedIndex + 1));
    }
  }
  return at;
}

function comparedHunks(built: readonly string[], typed: readonly string[]): Hunk[] {
  const common = commonLengths(built, typed);
  const hunks: Hunk[] = [];
  let builtIndex = 0;
  let typedIndex = 0;

  const stepAt = (builtIndex: number, typedIndex: number): readonly [number, number] => {
    if (builtIndex < built.length && built[builtIndex] === typed[typedIndex]) return [1, 1];
    const isRemoval =
      typedIndex >= typed.length ||
      (builtIndex < built.length && common(builtIndex + 1, typedIndex) >= common(builtIndex, typedIndex + 1));
    return isRemoval ? [1, 0] : [0, 1];
  };

  while (builtIndex < built.length || typedIndex < typed.length) {
    const [builtStep, typedStep] = stepAt(builtIndex, typedIndex);

    if (builtStep !== typedStep) {
      hunks.push({
        builtFirst: builtIndex,
        builtEnd: builtIndex + builtStep,
        typedFirst: typedIndex,
        typedEnd: typedIndex + typedStep,
      });
    }
    builtIndex += builtStep;
    typedIndex += typedStep;
  }
  return merged(hunks);
}

/**
 * shortcut: a changed middle past `MAX_DIFF_CELLS` is one hunk; use a linear-space diff if big files need finer ones.
 */
function diffHunks(built: readonly string[], typed: readonly string[]): Hunk[] {
  const shorter = Math.min(built.length, typed.length);
  let start = 0;
  while (start < shorter && built[start] === typed[start]) start += 1;
  let end = 0;
  while (end < shorter - start && built[built.length - 1 - end] === typed[typed.length - 1 - end]) end += 1;

  const builtMiddle = built.slice(start, built.length - end);
  const typedMiddle = typed.slice(start, typed.length - end);
  if (builtMiddle.length === 0 && typedMiddle.length === 0) return [];
  if (builtMiddle.length * typedMiddle.length > MAX_DIFF_CELLS) {
    return [
      {
        builtFirst: start,
        builtEnd: start + builtMiddle.length,
        typedFirst: start,
        typedEnd: start + typedMiddle.length,
      },
    ];
  }
  return comparedHunks(builtMiddle, typedMiddle).map((hunk) => ({
    builtFirst: hunk.builtFirst + start,
    builtEnd: hunk.builtEnd + start,
    typedFirst: hunk.typedFirst + start,
    typedEnd: hunk.typedEnd + start,
  }));
}

/**
 * Hunks that touch become one, so growing a hunk by a line only ever takes a line both texts share.
 */
function merged(hunks: readonly Hunk[]): Hunk[] {
  const joined: Hunk[] = [];

  for (const hunk of [...hunks].sort((first, second) => first.builtFirst - second.builtFirst)) {
    const last = joined.at(-1);

    if (last === undefined || hunk.builtFirst > last.builtEnd) joined.push({ ...hunk });
    else
      Object.assign(last, {
        builtEnd: Math.max(last.builtEnd, hunk.builtEnd),
        typedEnd: Math.max(last.typedEnd, hunk.typedEnd),
      });
  }
  return joined;
}

/**
 * A hunk needs a line of code, which the compiler maps (an added line borrows the one above), and has to cover
 * every earlier edit it touches, whose lines on disk it takes over.
 */
function growthOf(hunk: Hunk, built: readonly string[], edits: readonly LineEdit[]): Growth {
  const hasCode = built.slice(hunk.builtFirst, hunk.builtEnd).some((line) => !HAS_NO_CODE.test(line));
  const startsAbove = (edit: LineEdit) => edit.firstLine < hunk.builtFirst && rangeOf(edit).last >= hunk.builtFirst;
  const endsBelow = (edit: LineEdit) => edit.firstLine < hunk.builtEnd && rangeOf(edit).last >= hunk.builtEnd;

  if (!hasCode && hunk.builtFirst > 0) return -1;
  if (!hasCode) return hunk.builtEnd < built.length ? 1 : 0;
  if (edits.some(startsAbove)) return -1;
  return edits.some(endsBelow) ? 1 : 0;
}

const grown = (hunk: Hunk, growth: Growth): Hunk =>
  growth < 0
    ? { ...hunk, builtFirst: hunk.builtFirst - 1, typedFirst: hunk.typedFirst - 1 }
    : { ...hunk, builtEnd: hunk.builtEnd + growth, typedEnd: hunk.typedEnd + growth };

/**
 * The stretches of the built lines the typed file changes, each as one block edit; `edits` are the file's earlier
 * ones, all laid over the same built lines.
 */
export function fileHunks(built: readonly string[], typed: readonly string[], edits: readonly LineEdit[]): FileHunk[] {
  let hunks = merged(diffHunks(built, typed));

  for (let index = 0; index !== -1; index = hunks.findIndex((hunk) => growthOf(hunk, built, edits) !== 0)) {
    const hunk = hunks[index];
    if (hunk !== undefined) hunks = merged(hunks.with(index, grown(hunk, growthOf(hunk, built, edits))));
  }
  return hunks.map((hunk) => ({
    range: { first: hunk.builtFirst, last: hunk.builtEnd - 1 },
    text: typed.slice(hunk.typedFirst, hunk.typedEnd).join('\n'),
  }));
}
