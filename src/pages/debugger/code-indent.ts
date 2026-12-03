const DEFAULT_INDENT = '    ';

const MAX_INDENT_WIDTH = 8;

const OPENS_BLOCK = /[{[(]\s*$/;

/**
 * The file's own indent step: tabs when most indented lines use them, else the narrowest space indent, skipping
 * the one-space ` * ` of comment blocks.
 */
export function indentUnit(lines: readonly string[]): string {
  const tabbed = lines.filter((line) => line.startsWith('\t')).length;
  const widths = lines.flatMap((line) => {
    const width = /^ +/.exec(line)?.[0].length ?? 0;
    const isCommentStar = line.trimStart().startsWith('*');

    return width >= 2 && width <= MAX_INDENT_WIDTH && !isCommentStar ? [width] : [];
  });

  if (tabbed > widths.length) return '\t';
  return widths.length === 0 ? DEFAULT_INDENT : ' '.repeat(Math.min(...widths));
}

export const lineStart = (text: string, position: number): number => text.lastIndexOf('\n', position - 1) + 1;

const CLOSERS: Readonly<Record<string, string>> = { '{': '}', '(': ')', '[': ']' };

/**
 * A bracket closes itself only before the end of the line, a space or another closer, as in an editor: typed
 * before a name, it is likely wrapping it.
 */
const CLOSES_HERE = /^(?:$|[\s)\]}])/;

/**
 * What Enter types and where the caret ends up within it: the break, the current line's indentation, one step more
 * after an opening bracket, and the closer pushed to its own line when the caret sat between a pair.
 */
export function lineBreak(text: string, caret: number, unit: string): { typed: string; caretOffset: number } {
  const before = text.slice(lineStart(text, caret), caret);
  const indentation = /^[ \t]*/.exec(before)?.[0] ?? '';
  const opened = `\n${indentation}${OPENS_BLOCK.test(before) ? unit : ''}`;
  const closer = CLOSERS[before.trimEnd().at(-1) ?? ''];
  const isInPair = closer !== undefined && text[caret] === closer;

  return { typed: isInPair ? `${opened}\n${indentation}` : opened, caretOffset: opened.length };
}

/**
 * The closer an opening bracket brings along, if it should.
 */
export function closerFor(key: string, text: string, caret: number): string | undefined {
  const closer = CLOSERS[key];

  return closer !== undefined && CLOSES_HERE.test(text.slice(caret)) ? closer : undefined;
}

/**
 * A closer typed right before the same closer steps over it instead of doubling it.
 */
export const stepsOverCloser = (key: string, text: string, caret: number): boolean =>
  Object.values(CLOSERS).includes(key) && text[caret] === key;

/**
 * How many characters Shift+Tab takes from the start of the caret's line: one step at most.
 */
export function outdentLength(text: string, caret: number, unit: string): number {
  const indentation = /^[ \t]*/.exec(text.slice(lineStart(text, caret)))?.[0] ?? '';

  return indentation.startsWith('\t') ? 1 : Math.min(indentation.length, unit.length);
}
