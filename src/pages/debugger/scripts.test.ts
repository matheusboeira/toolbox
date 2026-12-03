import { describe, expect, it } from 'vitest';
import {
  breakpointCondition,
  breakpointKey,
  breakpointTarget,
  describeValue,
  isBreakpoint,
  isExpandable,
  type LoadedScript,
  scriptUrlPattern,
  sourceLine,
  sourceLines,
  withBreakpointRule,
} from './scripts.ts';

const LOGIN = 'http://localhost:9090/src/Login.tsx';

/**
 * Generated line 0 maps to original line 0, generated line 2 to original line 3.
 */
const mapped = (): LoadedScript => ({
  scriptId: '7',
  url: `${LOGIN}?t=123`,
  sources: [LOGIN],
  encodedMappings: 'AAAA;;AAGA',
});

const plain: LoadedScript = {
  scriptId: '8',
  url: 'http://localhost:9090/inline.js',
  sources: [],
  encodedMappings: undefined,
};

describe('sourceLine', () => {
  it('maps a paused position back to its original file and line', () => {
    expect(sourceLine(mapped(), { line: 2, column: 4 })).toEqual({ sourceUrl: LOGIN, line: 3 });
  });

  it('keeps the generated position when there is no map', () => {
    expect(sourceLine(plain, { line: 5, column: 0 })).toEqual({ sourceUrl: plain.url, line: 5 });
  });
});

describe('breakpointTarget', () => {
  it('lands on the next line that has code', () => {
    const script = mapped();
    const [source] = sourceLines(script, ['a\nb\nc\nd']);

    expect(source && breakpointTarget(script, source, 1)).toMatchObject({ lineNumber: 2, columnNumber: 0, line: 3 });
    expect(source && breakpointTarget(script, source, 9)).toBeUndefined();
  });

  it('uses the line itself in a script without a map', () => {
    const source = { url: plain.url, scriptId: '8', sourceIndex: undefined, lines: [] };

    expect(breakpointTarget(plain, source, 4)).toMatchObject({ lineNumber: 4, line: 4 });
  });
});

describe('scriptUrlPattern', () => {
  it('matches the script with or without a reload query', () => {
    const pattern = new RegExp(scriptUrlPattern(`${LOGIN}?t=1`));

    expect(pattern.test(LOGIN)).toBe(true);
    expect(pattern.test(`${LOGIN}?t=2`)).toBe(true);
    expect(pattern.test(`${LOGIN}x`)).toBe(false);
  });
});

describe('sourceLines', () => {
  it('splits contents into lines and skips sources without them', () => {
    const script = { ...mapped(), sources: [LOGIN, 'http://localhost:9090/src/b.ts'] };

    expect(sourceLines(script, ['a\r\nb', null])).toEqual([
      { url: LOGIN, scriptId: '7', sourceIndex: 0, lines: ['a', 'b'] },
    ]);
  });
});

describe('saved breakpoints', () => {
  it('keeps only well-formed entries from storage', () => {
    expect(isBreakpoint({ sourceUrl: LOGIN, line: 3 })).toBe(true);
    expect(isBreakpoint({ sourceUrl: LOGIN, line: 1.5 })).toBe(false);
    expect(isBreakpoint({ line: 3 })).toBe(false);
    expect(isBreakpoint(null)).toBe(false);
  });

  it('tells breakpoints apart by file and line', () => {
    expect(breakpointKey({ sourceUrl: LOGIN, line: 3 })).not.toBe(breakpointKey({ sourceUrl: LOGIN, line: 4 }));
  });
});

describe('breakpoint rules', () => {
  const plain = { sourceUrl: LOGIN, line: 3, isOn: false };

  it('keeps one rule at a time and drops it for empty text', () => {
    const conditional = withBreakpointRule(plain, 'condition', ' user.id === 3 ');
    const logpoint = withBreakpointRule(conditional, 'logMessage', "'id', user.id");

    expect(conditional).toEqual({ ...plain, condition: 'user.id === 3' });
    expect(logpoint).toEqual({ ...plain, logMessage: "'id', user.id" });
    expect(withBreakpointRule(logpoint, 'logMessage', '  ')).toEqual(plain);
  });

  it('turns a logpoint into a condition that logs and keeps running', () => {
    expect(breakpointCondition(plain)).toBeUndefined();
    expect(breakpointCondition({ ...plain, condition: 'isAdmin' })).toBe('isAdmin');
    expect(breakpointCondition({ ...plain, logMessage: "'id', user.id" })).toBe("console.log('id', user.id), false");
  });
});

describe('isExpandable', () => {
  it('opens objects but not null or primitives', () => {
    expect(isExpandable({ type: 'object', objectId: '1' })).toBe(true);
    expect(isExpandable({ type: 'object', subtype: 'null' })).toBe(false);
    expect(isExpandable({ type: 'number', value: 1 })).toBe(false);
  });
});

describe('describeValue', () => {
  it('quotes strings and uses the description of everything else', () => {
    expect(describeValue({ type: 'string', value: 'ana' })).toBe('"ana"');
    expect(describeValue({ type: 'object', description: 'Array(2)' })).toBe('Array(2)');
    expect(describeValue({ type: 'boolean', value: true })).toBe('true');
    expect(describeValue({ type: 'undefined' })).toBe('undefined');
  });
});
