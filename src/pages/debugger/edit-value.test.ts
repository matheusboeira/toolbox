import { describe, expect, it } from 'vitest';
import { asExpression, callArgument, exceptionMessage, initialEditText, isEditableScope } from './edit-value.ts';

describe('asExpression', () => {
  it('reads an object literal as an object, even with a trailing comment', () => {
    expect(new Function(`return ${asExpression('{ id: 1 }')}`)()).toEqual({ id: 1 });
    expect(new Function(`return ${asExpression('42 // answer')}`)()).toBe(42);
  });
});

describe('callArgument', () => {
  it('passes values the way the protocol expects', () => {
    expect(callArgument({ type: 'string', value: 'ana' })).toEqual({ value: 'ana' });
    expect(callArgument({ type: 'object', subtype: 'null', value: null })).toEqual({ value: null });
    expect(callArgument({ type: 'object', objectId: '7' })).toEqual({ objectId: '7' });
    expect(callArgument({ type: 'number', unserializableValue: '-0' })).toEqual({ unserializableValue: '-0' });
    expect(callArgument({ type: 'undefined' })).toEqual({});
  });
});

describe('exceptionMessage', () => {
  it('prefers the thrown error over the generic text', () => {
    expect(
      exceptionMessage({
        text: 'Uncaught',
        exception: { type: 'object', description: 'ReferenceError: novo is not defined' },
      }),
    ).toBe('ReferenceError: novo is not defined');
    expect(exceptionMessage({ text: 'Uncaught' })).toBe('Uncaught');
  });
});

describe('editing helpers', () => {
  it('starts objects empty and primitives with their value', () => {
    expect(initialEditText('"ana"', false)).toBe('"ana"');
    expect(initialEditText('Array(3)', true)).toBe('');
  });

  it('edits only the scopes the browser changes in place', () => {
    expect(isEditableScope('local')).toBe(true);
    expect(isEditableScope('closure')).toBe(true);
    expect(isEditableScope('block')).toBe(false);
    expect(isEditableScope('module')).toBe(false);
  });
});
