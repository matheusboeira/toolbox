import { describe, expect, it } from 'vitest';
import { closerFor, indentUnit, lineBreak, outdentLength, stepsOverCloser } from './code-indent.ts';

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
