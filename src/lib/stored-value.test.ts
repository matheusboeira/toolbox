import { describe, expect, it } from 'vitest';
import { hasShapeOf, isOneOf, isRecordOf, storedValue } from './stored-value.ts';

const BROWSERS = ['edge', 'chrome'] as const;

describe('storedValue', () => {
  const isBrowser = isOneOf(BROWSERS);

  it('reads back what was saved', () => {
    expect(storedValue('"chrome"', 'edge', isBrowser)).toBe('chrome');
  });

  it('falls back when nothing, something broken or something of another shape was saved', () => {
    expect(storedValue(undefined, 'edge', isBrowser)).toBe('edge');
    expect(storedValue('{not json', 'edge', isBrowser)).toBe('edge');
    expect(storedValue('"firefox"', 'edge', isBrowser)).toBe('edge');
  });
});

describe('isRecordOf', () => {
  const isCounts = isRecordOf((value): value is number => typeof value === 'number');

  it('accepts an object whose values all fit', () => {
    expect(isCounts({ a: 1, b: 2 })).toBe(true);
    expect(isCounts({})).toBe(true);
    expect(isCounts({ a: '1' })).toBe(false);
    expect(isCounts([1])).toBe(false);
    expect(isCounts(null)).toBe(false);
  });
});

describe('hasShapeOf', () => {
  const isScope = hasShapeOf({ include: '', exclude: '' });

  it('checks each field of the example by type', () => {
    expect(isScope({ include: '*.ts', exclude: '' })).toBe(true);
    expect(isScope({ include: '*.ts' })).toBe(false);
    expect(isScope({ include: 1, exclude: '' })).toBe(false);
    expect(isScope('scope')).toBe(false);
  });
});
