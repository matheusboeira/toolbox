import { describe, expect, it } from 'vitest';
import { quickOpenFiles } from './quick-open.ts';

const origin = 'http://localhost:5173';
const urls = [
  `${origin}/src/pages/auth/sign-in.form.tsx`,
  `${origin}/src/hooks/useAuth.ts`,
  `${origin}/src/lib/queue.ts`,
  `${origin}/node_modules/.vite/deps/auth-lib.js`,
  `${origin}/src/auth/index.ts`,
];

const names = (query: string, recent: readonly string[] = []) =>
  quickOpenFiles(query, urls, recent).map((file) => file.name);

describe('quickOpenFiles', () => {
  it('ranks name matches first, then folder matches, dependencies last', () => {
    expect(names('auth')).toEqual(['useAuth.ts', 'auth-lib.js', 'index.ts', 'sign-in.form.tsx']);
    expect(names('uau')).toEqual(['useAuth.ts', 'auth-lib.js']);
  });

  it('marks the matched characters in the name, and none for a folder match', () => {
    const [first, ...rest] = quickOpenFiles('sgnfrm', urls, []);

    expect(first?.ranges).toEqual([
      [0, 1],
      [2, 4],
      [8, 9],
      [10, 12],
    ]);
    expect(rest).toEqual([]);
    expect(quickOpenFiles('pages', urls, [])[0]).toMatchObject({ name: 'sign-in.form.tsx', ranges: [] });
  });

  it('lists recent files first when nothing is typed, without dependencies', () => {
    expect(names('', [`${origin}/src/lib/queue.ts`])).toEqual([
      'queue.ts',
      'index.ts',
      'useAuth.ts',
      'sign-in.form.tsx',
    ]);
  });
});
