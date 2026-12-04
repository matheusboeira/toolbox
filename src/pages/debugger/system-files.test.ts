import { describe, expect, it } from 'vitest';
import type { FoundFile } from '@/api/search.ts';
import { filePathOf, searchRoots, systemHits, systemPathOf, systemUrl } from './system-files.ts';

const found = (path: string): FoundFile => ({
  path,
  name: path.split('\\').at(-1) ?? path,
  size: 1,
  modifiedMs: 0,
  hits: [{ line: 3, text: '  const total = 1;', ranges: [[8, 13]] }],
});

const everyUrl = () => true;

describe('systemUrl', () => {
  it('comes back to the same path, spaces and accents included', () => {
    const path = 'C:\\Users\\Ana\\Documentos\\relatório final.txt';

    expect(systemPathOf(systemUrl(path))).toBe(path);
  });

  it('is not taken for a page address', () => {
    expect(systemPathOf('http://localhost:5173/src/main.ts')).toBeUndefined();
  });
});

describe('filePathOf', () => {
  it('finds a page file in the project folder', () => {
    expect(filePathOf('C:\\app', 'http://localhost:5173/src/main.ts')).toBe('C:/app/src/main.ts');
  });

  it('finds a system file without a project folder', () => {
    expect(filePathOf(undefined, systemUrl('D:\\notes.md'))).toBe('D:\\notes.md');
  });
});

describe('searchRoots', () => {
  it('adds the project folder when no system folder holds it', () => {
    expect(searchRoots('C:\\app', ['D:\\docs'])).toEqual(['C:\\app', 'D:\\docs']);
  });

  it('leaves out a project folder inside a system folder, or equal to one', () => {
    expect(searchRoots('C:\\Projects\\app', ['C:\\Projects'])).toEqual(['C:\\Projects']);
    expect(searchRoots('C:\\Projects', ['c:\\projects\\'])).toEqual(['c:\\projects\\']);
  });
});

describe('systemHits', () => {
  it('leaves the project folder files to the page and counts lines from 0 without the indentation', () => {
    const hits = systemHits([found('C:\\app\\src\\main.ts'), found('D:\\docs\\total.ts')], 'C:\\app', everyUrl);

    expect(hits).toEqual([
      {
        url: systemUrl('D:\\docs\\total.ts'),
        diskPath: undefined,
        hits: [{ line: 2, text: 'const total = 1;', ranges: [[6, 11]] }],
      },
    ]);
  });

  it('keeps out files outside the scope', () => {
    expect(systemHits([found('D:\\docs\\total.ts')], undefined, () => false)).toEqual([]);
  });
});
