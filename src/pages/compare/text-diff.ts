import { diffLines, diffWordsWithSpace } from 'diff';

export const COMPARE_VIEWS = ['split', 'unified'] as const;

/**
 * Unchanged lines kept around each change, the rest folded away.
 */
const CONTEXT_LINES = 3;

const MIN_FOLDED_LINES = 2;

export const splitLines = (text: string): string[] => (text === '' ? [] : text.replace(/\r?\n$/, '').split(/\r?\n/));

function wordPieces(left: string, right: string): { left: LinePiece[]; right: LinePiece[] } {
  const pieces = { left: [] as LinePiece[], right: [] as LinePiece[] };

  for (const change of diffWordsWithSpace(left, right)) {
    if (!change.added) pieces.left.push({ text: change.value, isChanged: change.removed });
    if (!change.removed) pieces.right.push({ text: change.value, isChanged: change.added });
  }
  return pieces;
}

const plainPieces = (text: string): LinePiece[] => [{ text, isChanged: false }];

/**
 * Every line ends in a newline, or jsdiff would tell a last line apart from the same line followed by more. Its line
 * diff has no letter case option, and only its counts are read, so the compared text may be lowercased.
 */
function diffText(lines: string[], options: DiffOptions): string {
  const text = lines.map((line) => `${line}\n`).join('');

  return options.isIgnoringCase ? text.toLowerCase() : text;
}

/**
 * A changed line is paired with the added line in the same place, so its changed words can be shown.
 */
function changeBlock(removed: Line[], added: Line[]): ChangeBlock {
  const block: ChangeBlock = { kind: 'change', removed: [], added: [] };

  for (let place = 0; place < Math.max(removed.length, added.length); place += 1) {
    const left = removed[place];
    const right = added[place];
    const pieces = left && right ? wordPieces(left.text, right.text) : undefined;

    if (left) block.removed.push({ number: left.index + 1, pieces: pieces?.left ?? plainPieces(left.text) });
    if (right) block.added.push({ number: right.index + 1, pieces: pieces?.right ?? plainPieces(right.text) });
  }
  return block;
}

/**
 * The texts as runs of equal lines and of changes. Equal lines keep both numbers, and the left text when the options
 * make two different lines equal.
 */
export function diffBlocks(leftText: string, rightText: string, options: DiffOptions): DiffBlock[] {
  const left = splitLines(leftText);
  const right = splitLines(rightText);
  const changes = diffLines(diffText(left, options), diffText(right, options), {
    ignoreWhitespace: options.isIgnoringSpaces,
  });
  const blocks: DiffBlock[] = [];
  const position = { left: 0, right: 0 };
  let removed: Line[] = [];

  for (const change of changes) {
    const count = change.count;
    if (change.removed) {
      removed = take(left, position, 'left', count);
      continue;
    }
    if (change.added) {
      blocks.push(changeBlock(removed, take(right, position, 'right', count)));
      removed = [];
      continue;
    }
    if (removed.length > 0) blocks.push(changeBlock(removed, []));
    removed = [];
    blocks.push(sameBlock(left, position, count));
  }
  if (removed.length > 0) blocks.push(changeBlock(removed, []));
  return blocks;
}

function take(lines: string[], position: Position, side: keyof Position, count: number): Line[] {
  const start = position[side];
  position[side] += count;

  return lines.slice(start, start + count).map((text, offset) => ({ text, index: start + offset }));
}

function sameBlock(left: string[], position: Position, count: number): SameBlock {
  const lines = left.slice(position.left, position.left + count).map((text, offset) => ({
    text,
    leftNumber: position.left + offset + 1,
    rightNumber: position.right + offset + 1,
  }));

  position.left += count;
  position.right += count;
  return { kind: 'same', lines };
}

/**
 * The equal lines of a run that stay in sight: a few next to each change, all of them when only a line would fold.
 */
function visibleLines(block: SameBlock, hasChangeBefore: boolean, hasChangeAfter: boolean): FoldedLines {
  const head = hasChangeBefore ? CONTEXT_LINES : 0;
  const tail = hasChangeAfter ? CONTEXT_LINES : 0;
  const folded = block.lines.length - head - tail;

  if (folded < MIN_FOLDED_LINES) return { head: block.lines, folded: 0, tail: [] };
  return { head: block.lines.slice(0, head), folded, tail: block.lines.slice(block.lines.length - tail) };
}

function foldedSame(blocks: DiffBlock[], index: number, block: SameBlock): FoldedLines {
  return visibleLines(block, index > 0, index < blocks.length - 1);
}

export function splitRows(blocks: DiffBlock[]): DiffRows {
  return buildRows(blocks, (block, rows) => {
    for (let place = 0; place < Math.max(block.removed.length, block.added.length); place += 1) {
      rows.push({ kind: 'changed', left: block.removed[place], right: block.added[place] });
    }
  });
}

export function unifiedRows(blocks: DiffBlock[]): DiffRows {
  return buildRows(blocks, (block, rows) => {
    for (const left of block.removed) rows.push({ kind: 'changed', left, right: undefined });
    for (const right of block.added) rows.push({ kind: 'changed', left: undefined, right });
  });
}

function buildRows(blocks: DiffBlock[], pushChange: (block: ChangeBlock, rows: DiffRow[]) => void): DiffRows {
  const rows: DiffRow[] = [];
  const changeStarts: number[] = [];

  blocks.forEach((block, index) => {
    if (block.kind === 'change') {
      changeStarts.push(rows.length);
      pushChange(block, rows);
      return;
    }
    const { head, folded, tail } = foldedSame(blocks, index, block);
    rows.push(...head.map(sameRow));
    if (folded > 0) rows.push({ kind: 'fold', count: folded, key: `fold-${head.at(-1)?.leftNumber ?? 0}` });
    rows.push(...tail.map(sameRow));
  });
  return { rows, changeStarts };
}

const sameRow = (line: SameLine): DiffRow => ({ kind: 'same', ...line });

export function diffSummary(blocks: DiffBlock[]): DiffSummary {
  const changes = blocks.filter((block) => block.kind === 'change');

  return {
    added: changes.reduce((sum, block) => sum + block.added.length, 0),
    removed: changes.reduce((sum, block) => sum + block.removed.length, 0),
    changes: changes.length,
  };
}

export type CompareView = (typeof COMPARE_VIEWS)[number];

export type DiffOptions = { isIgnoringSpaces: boolean; isIgnoringCase: boolean };

export type LinePiece = { text: string; isChanged: boolean };

export type LineSide = { number: number; pieces: LinePiece[] };

type Line = { text: string; index: number };

type Position = { left: number; right: number };

type SameLine = { text: string; leftNumber: number; rightNumber: number };

type SameBlock = { kind: 'same'; lines: SameLine[] };

type ChangeBlock = { kind: 'change'; removed: LineSide[]; added: LineSide[] };

export type DiffBlock = SameBlock | ChangeBlock;

type FoldedLines = { head: SameLine[]; folded: number; tail: SameLine[] };

export type DiffRow =
  | ({ kind: 'same' } & SameLine)
  | { kind: 'changed'; left: LineSide | undefined; right: LineSide | undefined }
  | { kind: 'fold'; count: number; key: string };

export type DiffRows = { rows: DiffRow[]; changeStarts: number[] };

export type DiffSummary = { added: number; removed: number; changes: number };
