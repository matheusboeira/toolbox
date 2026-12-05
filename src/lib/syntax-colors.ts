import type { SyntaxStyle, SyntaxToken } from './highlight.ts';

const COMMENT = ['#6e7781', '#8b949e'] as const;
const KEYWORD = ['#cf222e', '#ff7b72'] as const;
const STRING = ['#0a3069', '#a5d6ff'] as const;
const CONSTANT = ['#0550ae', '#79c0ff'] as const;
const FUNCTION = ['#8250df', '#d2a8ff'] as const;
const TYPE = ['#953800', '#ffa657'] as const;
const TAG = ['#116329', '#7ee787'] as const;
const INVALID = ['#82071e', '#ffa198'] as const;

/**
 * GitHub's light and dark default themes, as tree-sitter capture names. A name without an entry falls back to its
 * parent (`function.method` to `function`), and one with no parent either keeps the text color.
 */
const CAPTURE_COLORS: Readonly<Record<string, readonly [light: string, dark: string]>> = {
  comment: COMMENT,
  keyword: KEYWORD,
  operator: KEYWORD,
  'punctuation.special': KEYWORD,
  string: STRING,
  'markup.raw': STRING,
  'markup.link': STRING,
  'string.escape': CONSTANT,
  escape: CONSTANT,
  'string.special.symbol': CONSTANT,
  'string.special.key': TAG,
  number: CONSTANT,
  boolean: CONSTANT,
  constant: CONSTANT,
  property: CONSTANT,
  attribute: CONSTANT,
  'markup.heading': CONSTANT,
  'variable.builtin': TYPE,
  function: FUNCTION,
  constructor: FUNCTION,
  type: TYPE,
  tag: TAG,
  'tag.error': INVALID,
  error: INVALID,
};

const styleOf = ([light, dark]: readonly [string, string]): SyntaxStyle => ({
  '--syntax-light': light,
  '--syntax-dark': dark,
});

const CAPTURE_STYLES = new Map(Object.entries(CAPTURE_COLORS).map(([name, colors]) => [name, styleOf(colors)]));

export function captureStyle(name: string): SyntaxStyle | undefined {
  for (let prefix = name; prefix !== ''; prefix = prefix.slice(0, Math.max(prefix.lastIndexOf('.'), 0))) {
    const style = CAPTURE_STYLES.get(prefix);
    if (style !== undefined) return style;
  }
  return undefined;
}

/**
 * Captures come ordered by where they start, so an inner node paints over the outer one around it. Two colored patterns
 * on the same node keep the first, and a capture without a color is skipped, as tree-sitter's own highlighter does: the
 * queries rely on it (`(identifier) @variable` comes before the patterns that name functions).
 */
function paint(length: number, captures: readonly Capture[]): (SyntaxStyle | undefined)[] {
  const styles: (SyntaxStyle | undefined)[] = new Array(length).fill(undefined);
  let previous: Capture | undefined;

  for (const capture of captures) {
    const style = captureStyle(capture.name);
    const isSameNode = previous?.startIndex === capture.startIndex && previous.endIndex === capture.endIndex;
    if (style === undefined || isSameNode) continue;

    previous = capture;
    styles.fill(style, capture.startIndex, capture.endIndex);
  }
  return styles;
}

/**
 * The text cut into lines of tokens, each a run of characters with one color.
 */
export function lineTokens(text: string, captures: readonly Capture[]): SyntaxToken[][] {
  const styles = paint(text.length, captures);
  const lines: SyntaxToken[][] = [];
  let lineStart = 0;

  for (const line of text.split('\n')) {
    const tokens: SyntaxToken[] = [];
    const lineEnd = lineStart + line.length;

    for (let runStart = lineStart, index = lineStart + 1; index <= lineEnd; index += 1) {
      if (index < lineEnd && styles[index] === styles[runStart]) continue;
      tokens.push({ content: text.slice(runStart, index), style: styles[runStart] });
      runStart = index;
    }
    lines.push(tokens);
    lineStart = lineEnd + 1;
  }
  return lines;
}

/**
 * Where a capture starts and ends, in UTF-16 code units of the text, as web-tree-sitter gives them.
 */
export type Capture = { name: string; startIndex: number; endIndex: number };
