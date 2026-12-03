import { describe, expect, it } from 'vitest';
import type { FoundFile } from '@/api/search.ts';
import { placeOf, resultRows } from './result-rows.ts';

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

describe('placeOf', () => {
  const roots = ['C:\\Projects', 'C:\\Projects\\toolbox\\', 'D:\\'];

  it('names the deepest search folder holding the file and the path below it', () => {
    expect(placeOf('C:\\Projects\\toolbox\\src\\App.tsx', roots)).toEqual({ rootName: 'toolbox', folder: 'src' });
    expect(placeOf('c:\\projects\\notes.md', roots)).toEqual({ rootName: 'Projects', folder: '' });
    expect(placeOf('D:\\games\\run.exe', roots)).toEqual({ rootName: 'D:', folder: 'games' });
  });

  it('keeps the full folder when no search folder holds the file', () => {
    expect(placeOf('E:\\other\\file.txt', roots)).toEqual({ rootName: undefined, folder: 'E:\\other' });
    expect(placeOf('C:\\ProjectsOld\\a.txt', roots)).toEqual({ rootName: undefined, folder: 'C:\\ProjectsOld' });
  });
});
