import { describe, expect, it } from 'vitest';
import type { FoundFile } from '@/api/search.ts';
import { EVERY_FILE } from '@/lib/file-scope.ts';
import { diskPathOf, diskUrl, relativeTo, withDiskHits } from './disk-hits.ts';
import type { Source } from './scripts.ts';
import { PLAIN_TEXT, scopeMatcher, searchSources } from './search-sources.ts';

const plain = (text: string) => ({ text, options: PLAIN_TEXT, scope: EVERY_FILE });

const PLACE = { origin: 'http://localhost:5173', folder: 'C:\\Projects\\app\\' };

const found = (relative: string, line: number, text: string): FoundFile => ({
  path: `C:\\Projects\\app\\${relative.replaceAll('/', '\\')}`,
  name: relative.split('/').at(-1) ?? relative,
  size: 1,
  modifiedMs: 0,
  hits: [{ line, text, ranges: [[10, 17]] }],
});

const source = (relative: string, lines: string[]): Source => ({
  url: `http://localhost:5173/${relative}`,
  scriptId: '1',
  sourceIndex: 0,
  lines,
});

describe('relativeTo', () => {
  it('takes the path inside the folder, ignoring case and slash direction', () => {
    expect(relativeTo('C:\\Projects\\App', 'c:\\projects\\app\\src\\main.tsx')).toBe('src/main.tsx');
  });

  it('is undefined outside the folder', () => {
    expect(relativeTo('C:\\Projects\\app', 'C:\\Projects\\application\\main.tsx')).toBeUndefined();
  });
});

describe('diskUrl', () => {
  it('serves the file by its project path', () => {
    expect(diskUrl(PLACE, 'src/sign in.tsx')).toBe('http://localhost:5173/src/sign%20in.tsx');
  });
});

describe('withDiskHits', () => {
  const loaded = [source('src/hooks/useAuth.ts', ['  backend.auth.signIn.index'])];
  const search = searchSources(loaded, plain('signIn.'));
  const context = { sources: loaded, isInScope: scopeMatcher(EVERY_FILE) };

  it('adds files the page has not loaded, with lines from 0 and the indent left out', () => {
    const disk = [found('src/pages/sign-in.form.tsx', 37, '    await signIn.mutateAsync()')];
    const result = withDiskHits(search, disk, PLACE, context);

    expect(result.files.at(-1)).toEqual({
      url: 'http://localhost:5173/src/pages/sign-in.form.tsx',
      diskPath: 'C:\\Projects\\app\\src\\pages\\sign-in.form.tsx',
      hits: [{ line: 36, text: 'await signIn.mutateAsync()', ranges: [[6, 13]] }],
    });
    expect(result.hitCount).toBe(2);
  });

  it('leaves out loaded files and files outside the scope', () => {
    const disk = [found('src/hooks/useAuth.ts', 1, 'backend.auth.signIn.index'), found('src/a.test.ts', 1, 'x')];
    const scoped = { ...context, isInScope: scopeMatcher({ include: '', exclude: '*.test.ts' }) };

    expect(withDiskHits(search, disk, PLACE, scoped)).toEqual(search);
  });
});

describe('diskPathOf', () => {
  it('finds the file a page address names in the project folder', () => {
    expect(diskPathOf('C:\\Projects\\app\\', 'http://localhost:5173/src/sign%20in.tsx?t=1')).toBe(
      'C:/Projects/app/src/sign in.tsx',
    );
  });
});
