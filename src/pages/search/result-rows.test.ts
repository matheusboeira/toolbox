import { describe, expect, it } from 'vitest';
import type { FoundFile } from '@/api/search.ts';
import { resultRows } from './result-rows.ts';

const file = (name: string, lines: number[]): FoundFile => ({
  path: `C:\\${name}`,
  name,
  size: 1,
  modifiedMs: 0,
  hits: lines.map((line) => ({ line, text: '', ranges: [] })),
});

describe('resultRows', () => {
  it('puts each file before its matched lines', () => {
    expect(resultRows([file('a.ts', [3, 4]), file('b.exe', [])])).toEqual([
      { fileIndex: 0, hitIndex: undefined },
      { fileIndex: 0, hitIndex: 0 },
      { fileIndex: 0, hitIndex: 1 },
      { fileIndex: 1, hitIndex: undefined },
    ]);
  });
});
