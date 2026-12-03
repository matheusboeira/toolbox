import { describe, expect, it } from 'vitest';
import {
  entryOf,
  formattedText,
  type LOG_LEVELS,
  MAX_LOG_ENTRIES,
  shownEntries,
  valueText,
  withEntries,
} from './console-entries.ts';

const frame = { scriptId: '7', url: 'http://app/main.js', lineNumber: 3, columnNumber: 9 };

describe('entryOf', () => {
  it('joins console arguments, strings bare, with the calling line', () => {
    const entry = entryOf(
      {
        method: 'Runtime.consoleAPICalled',
        params: {
          type: 'warning',
          args: [
            { type: 'string', value: 'count' },
            { type: 'number', value: 2, description: '2' },
          ],
          timestamp: 1,
          stackTrace: { callFrames: [frame] },
        },
      },
      0,
    );

    expect(entry).toEqual({
      id: 0,
      level: 'warning',
      text: 'count 2',
      place: { scriptId: '7', url: 'http://app/main.js', line: 3, column: 9 },
      timestamp: 1,
    });
  });

  it('shows an uncaught exception as an error with its stack', () => {
    const entry = entryOf(
      {
        method: 'Runtime.exceptionThrown',
        params: {
          timestamp: 2,
          exceptionDetails: {
            text: 'Uncaught',
            exception: { type: 'object', description: 'TypeError: x is undefined' },
            lineNumber: 0,
            columnNumber: 0,
          },
        },
      },
      1,
    );

    expect(entry).toMatchObject({ level: 'error', text: 'TypeError: x is undefined' });
  });

  it('takes browser log entries, unknown levels as plain logs', () => {
    const entry = entryOf(
      { method: 'Log.entryAdded', params: { entry: { level: 'other', text: 'hi', timestamp: 3 } } },
      2,
    );

    expect(entry).toMatchObject({ level: 'log', text: 'hi', place: undefined });
  });
});

describe('formattedText', () => {
  const text = (value: string) => ({ type: 'string', value });
  const number = (value: number) => ({ type: 'number', value, description: String(value) });

  it('fills format strings in turn and appends what is left', () => {
    expect(formattedText([text('%s has %d items (%f)'), text('cart'), number(3.7), number(1.5), number(9)])).toBe(
      'cart has 3 items (1.5) 9',
    );
  });

  it('drops %c and its style', () => {
    expect(formattedText([text('%cBold%c plain'), text('font-weight: bold'), text('')])).toBe('Bold plain');
  });

  it('keeps a format with no argument left, and leaves non-string first arguments alone', () => {
    expect(formattedText([text('%s and %o'), text('one')])).toBe('one and %o');
    expect(formattedText([number(1), text('%s')])).toBe('1 %s');
  });
});

describe('valueText', () => {
  it('previews plain objects and arrays, and describes the rest', () => {
    const preview = (properties: { name: string; type: string; value: string }[], overflow = false) => ({
      overflow,
      properties,
    });

    expect(
      valueText({
        type: 'object',
        description: 'Object',
        preview: preview([
          { name: 'a', type: 'number', value: '1' },
          { name: 'b', type: 'string', value: 'x' },
        ]),
      }),
    ).toBe('{a: 1, b: "x"}');
    expect(
      valueText({
        type: 'object',
        subtype: 'array',
        description: 'Array(9)',
        preview: preview([{ name: '0', type: 'number', value: '1' }], true),
      }),
    ).toBe('Array(9) [1, …]');
    expect(valueText({ type: 'string', value: 'hi' })).toBe('"hi"');
  });
});

describe('entries', () => {
  const entry = (id: number, level: (typeof LOG_LEVELS)[number], text: string) => ({
    id,
    level,
    text,
    place: undefined,
    timestamp: id,
  });

  it('keeps the newest ones only', () => {
    const many = Array.from({ length: MAX_LOG_ENTRIES }, (_, id) => entry(id, 'log', 'a'));

    expect(withEntries(many, [entry(MAX_LOG_ENTRIES, 'log', 'b')]).at(0)?.id).toBe(1);
  });

  it('filters by text and level', () => {
    const entries = [entry(0, 'error', 'Boom'), entry(1, 'log', 'boom'), entry(2, 'error', 'other')];

    expect(shownEntries(entries, 'boom', new Set(['error'])).map(({ id }) => id)).toEqual([0]);
  });
});
