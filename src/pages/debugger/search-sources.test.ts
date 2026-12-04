import { describe, expect, it } from 'vitest';
import type { ContentOptions } from '@/api/search.ts';
import { EVERY_FILE } from '@/lib/file-scope.ts';
import type { Source } from './scripts.ts';
import {
  groupedRows,
  hitRows,
  MAX_SOURCE_HITS,
  PLAIN_TEXT,
  scopeMatcher,
  searchSources,
  textPattern,
} from './search-sources.ts';

const plain = (text: string) => ({ text, options: PLAIN_TEXT, scope: EVERY_FILE });

const source = (url: string, lines: string[]): Source => ({ url, scriptId: url, sourceIndex: 0, lines });

const LOGIN = source('http://localhost:9090/src/Login.tsx', [
  'export function Login() {',
  '  const { setToken } = useAuth();',
  '    setToken(res.token); setToken(x);',
]);

const AUTH = source('http://localhost:9090/src/auth.ts', ['const [token, setToken] = useState();']);

const LIBRARY = source('http://localhost:9090/node_modules/.vite/deps/react.js', ['setToken']);

describe('searchSources', () => {
  it('finds every line with the term, in files sorted by path, skipping libraries', () => {
    const search = searchSources([LOGIN, LIBRARY, AUTH], plain('SETTOKEN'));

    expect(search.files.map((file) => file.url)).toEqual([AUTH.url, LOGIN.url]);
    expect(search.files[1]?.hits.map((hit) => hit.line)).toEqual([1, 2]);
    expect(search.hitCount).toBe(3);
    expect(search.isTruncated).toBe(false);
  });

  it('drops the indentation and moves the ranges with it', () => {
    const [, second] = searchSources([LOGIN], plain('setToken')).files[0]?.hits ?? [];

    expect(second).toEqual({
      line: 2,
      text: 'setToken(res.token); setToken(x);',
      ranges: [
        [0, 8],
        [21, 29],
      ],
    });
  });

  it('stops at the limit and says so', () => {
    const many = source(
      'http://localhost:9090/src/many.ts',
      Array.from({ length: MAX_SOURCE_HITS + 5 }, () => 'x'),
    );
    const search = searchSources([many, AUTH], plain('x'));

    expect(search.hitCount).toBe(MAX_SOURCE_HITS);
    expect(search.isTruncated).toBe(true);
  });

  it('finds nothing for a blank query', () => {
    expect(searchSources([LOGIN], plain('  ')).files).toEqual([]);
  });
});

describe('textPattern', () => {
  const linesWith = (query: string, options: Partial<ContentOptions>) =>
    searchSources([LOGIN, AUTH], { ...plain(query), options: { ...PLAIN_TEXT, ...options } }).hitCount;

  it('tells case apart only when asked', () => {
    expect(linesWith('SETTOKEN', {})).toBe(3);
    expect(linesWith('SETTOKEN', { isCaseSensitive: true })).toBe(0);
  });

  it('takes whole words only when asked', () => {
    expect(linesWith('token', {})).toBe(3);
    expect(linesWith('token', { isWholeWord: true })).toBe(2);
    expect(linesWith('Token', { isWholeWord: true, isCaseSensitive: true })).toBe(0);
  });

  it('reads the query as a regular expression only when asked', () => {
    expect(linesWith('set.oken\\(', {})).toBe(0);
    expect(linesWith('set.oken\\(', { isRegex: true })).toBe(1);
  });

  it('says a broken regular expression is invalid instead of searching', () => {
    const search = searchSources([LOGIN], { ...plain('use('), options: { ...PLAIN_TEXT, isRegex: true } });

    expect(textPattern('use(', { ...PLAIN_TEXT, isRegex: true })).toBeUndefined();
    expect(search.isInvalidPattern).toBe(true);
    expect(searchSources([LOGIN], plain('use(')).isInvalidPattern).toBe(false);
  });
});

describe('hitRows', () => {
  it('puts a header before the lines of each file', () => {
    const rows = hitRows(searchSources([LOGIN, AUTH], plain('setToken')).files, new Set());

    expect(rows.map((row) => row.type)).toEqual(['file', 'hit', 'file', 'hit', 'hit']);
    expect(rows[2]).toMatchObject({ type: 'file', url: LOGIN.url, count: 2, firstLine: 1, isOpen: true });
  });

  it('hides the lines of a collapsed file and keeps its header', () => {
    const rows = hitRows(searchSources([LOGIN, AUTH], plain('setToken')).files, new Set([LOGIN.url]));

    expect(rows.map((row) => row.type)).toEqual(['file', 'hit', 'file']);
    expect(rows[2]).toMatchObject({ type: 'file', url: LOGIN.url, count: 2, isOpen: false });
  });
});

describe('groupedRows', () => {
  const files = () => searchSources([LOGIN, AUTH], plain('setToken')).files;

  it('adds no group heading without system hits', () => {
    expect(groupedRows(files(), undefined, new Set()).map((row) => row.type)).toEqual(
      hitRows(files(), new Set()).map((row) => row.type),
    );
  });

  it('heads the page and the system hits with their counts, keeping an empty system group', () => {
    const rows = groupedRows(files(), [], new Set());

    expect(rows[0]).toEqual({ type: 'group', group: 'page', count: 3 });
    expect(rows.at(-1)).toEqual({ type: 'group', group: 'system', count: 0 });
  });

  it('leaves out an empty page group', () => {
    expect(groupedRows([], [], new Set())).toEqual([{ type: 'group', group: 'system', count: 0 }]);
  });
});

describe('scopeMatcher', () => {
  const url = (path: string) => `http://localhost:9090/${path}`;
  const matches = (include: string, exclude: string, path: string) => scopeMatcher({ include, exclude })(url(path));

  it('takes every file when both lists are empty', () => {
    expect(matches('', '', 'src/App.tsx')).toBe(true);
  });

  it('matches a name glob in any folder', () => {
    expect(matches('*.css, *.html', '', 'src/styles/index.css')).toBe(true);
    expect(matches('*.css, *.html', '', 'src/App.tsx')).toBe(false);
  });

  it('matches a folder name anywhere and a path from the root with everything inside', () => {
    expect(matches('components', '', 'src/components/Form/Form.tsx')).toBe(true);
    expect(matches('src/components', '', 'src/components/Form/Form.tsx')).toBe(true);
    expect(matches('components/Form', '', 'src/components/Form/Form.tsx')).toBe(false);
    expect(matches('**/Form/*.tsx', '', 'src/components/Form/Form.tsx')).toBe(true);
  });

  it('drops excluded files even when included', () => {
    expect(matches('*.tsx', '*.test.tsx', 'src/App.test.tsx')).toBe(false);
    expect(matches('*.tsx', '*.test.tsx', 'src/App.tsx')).toBe(true);
  });

  it('ignores case and a leading ./', () => {
    expect(matches('./SRC/app.TSX', '', 'src/App.tsx')).toBe(true);
  });
});

describe('searchSources with a scope', () => {
  it('searches only the files in scope', () => {
    const search = searchSources([LOGIN, AUTH], { ...plain('setToken'), scope: { include: '*.ts', exclude: '' } });

    expect(search.files.map((file) => file.url)).toEqual([AUTH.url]);
  });
});
