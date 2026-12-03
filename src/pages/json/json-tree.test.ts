import { describe, expect, it } from 'vitest';
import { containerIds, jsonRows, pathId, pathText, ROOT_ID } from './json-tree.ts';

const DOCUMENT = { user: { name: 'Ana', tags: ['a', 'b'] }, count: 2 };

describe('jsonRows', () => {
  it('shows only the root while nothing is open', () => {
    expect(jsonRows(DOCUMENT, new Set()).map((row) => row.id)).toEqual([ROOT_ID]);
  });

  it('lists the children of open containers, in order', () => {
    const rows = jsonRows(DOCUMENT, new Set([ROOT_ID, pathId(['user'])]));

    expect(rows.map((row) => row.path)).toEqual([[], ['user'], ['user', 'name'], ['user', 'tags'], ['count']]);
    expect(rows.map((row) => row.childCount)).toEqual([2, 2, undefined, 2, undefined]);
  });

  it('never opens a plain value', () => {
    expect(jsonRows(42, new Set([ROOT_ID]))).toEqual([
      { id: ROOT_ID, path: [], value: 42, childCount: undefined, isOpen: false },
    ]);
  });
});

describe('containerIds', () => {
  it('lists every object and array, the root first', () => {
    expect(containerIds(DOCUMENT)).toEqual([ROOT_ID, pathId(['user']), pathId(['user', 'tags'])]);
  });
});

describe('pathText', () => {
  it('reads like JavaScript', () => {
    expect(pathText([])).toBe('$');
    expect(pathText(['user', 'tags', 0])).toBe('$.user.tags[0]');
    expect(pathText(['first name', '1st'])).toBe('$["first name"]["1st"]');
  });
});
