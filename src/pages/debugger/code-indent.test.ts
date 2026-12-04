import { describe, expect, it } from 'vitest';
import {
  closerFor,
  indentBlock,
  indentUnit,
  lineBreak,
  outdentBlock,
  outdentLength,
  selectedLines,
  stepsOverCloser,
} from './code-indent.ts';

describe('indentUnit', () => {
  it('follows the file, ignoring comment stars, and falls back to four spaces', () => {
    expect(indentUnit(['if (a) {', '  run()', '    /**', '     * why', '}'])).toBe('  ');
    expect(indentUnit(['if (a) {', '\trun()', '}'])).toBe('\t');
    expect(indentUnit(['run()'])).toBe('    ');
  });
});

describe('lineBreak', () => {
  it('keeps the line indentation and adds a step after an opening bracket', () => {
    expect(lineBreak('  run()', 7, '  ')).toEqual({ typed: '\n  ', caretOffset: 3 });
    expect(lineBreak('a\n  if (x) {', 12, '  ')).toEqual({ typed: '\n    ', caretOffset: 5 });
    expect(lineBreak('  run(a, b)', 8, '  ')).toEqual({ typed: '\n  ', caretOffset: 3 });
  });

  it('puts the closer of a pair on its own line, with the caret on the line between', () => {
    expect(lineBreak('  if (x) {}', 10, '  ')).toEqual({ typed: '\n    \n  ', caretOffset: 5 });
  });
});

describe('closerFor', () => {
  it('closes a bracket at the end of a line or before a closer, not before a name', () => {
    expect(closerFor('{', 'if (x) ', 7)).toBe('}');
    expect(closerFor('[', 'run()', 4)).toBe(']');
    expect(closerFor('(', 'run name', 4)).toBeUndefined();
    expect(closerFor('a', '', 0)).toBeUndefined();
  });
});

describe('stepsOverCloser', () => {
  it('steps over the same closer only', () => {
    expect(stepsOverCloser('}', '{}', 1)).toBe(true);
    expect(stepsOverCloser(')', '{}', 1)).toBe(false);
  });
});

describe('outdentLength', () => {
  it('takes one step at most from the caret line', () => {
    expect(outdentLength('a\n      run()', 9, '    ')).toBe(4);
    expect(outdentLength('a\n  run()', 5, '    ')).toBe(2);
    expect(outdentLength('\t\trun()', 3, '  ')).toBe(1);
  });
});

describe('selectedLines', () => {
  it('widens a selection to whole lines, leaving out the line after a trailing break', () => {
    expect(selectedLines('ab\ncd\nef', 1, 4)).toEqual({ start: 0, end: 5 });
    expect(selectedLines('ab\ncd\nef', 0, 3)).toEqual({ start: 0, end: 2 });
    expect(selectedLines('ab\ncd', 4, 5)).toEqual({ start: 3, end: 5 });
  });
});

describe('indentBlock and outdentBlock', () => {
  it('shift every line one step, leaving blank lines alone', () => {
    expect(indentBlock('a\n\n  b', '  ')).toBe('  a\n\n    b');
    expect(outdentBlock('    a\n  b\nc\n\tdone', '    ')).toBe('a\nb\nc\ndone');
  });
});
