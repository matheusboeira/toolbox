import { describe, expect, it } from 'vitest';
import {
  type FileRowOptions,
  fileRows,
  folderOfFile,
  isHiddenByFilter,
  isInternalSource,
  isListedFile,
} from './file-rows.ts';

const options = (changes: Partial<FileRowOptions> = {}): FileRowOptions => ({
  filter: '',
  isInternalShown: false,
  collapsedFolders: new Set(),
  ...changes,
});

const urls = [
  'http://localhost:9090/@vite/client',
  'http://localhost:9090/src/pages/auth/sign-in/sign-in.schema.ts',
  'http://localhost:9090/src/components/Form/Contents.tsx',
  'http://localhost:9090/src/pages/auth/sign-in/sign-in.form.tsx?t=1712',
  'http://localhost:9090/src/components/ClipboardButton.tsx',
  'http://localhost:9090/node_modules/.vite/deps/react-dom.js',
  '__vite-optional-peer-dep:@emotion/is-prop-valid:framer-motion',
];

describe('isInternalSource', () => {
  it('spots what the dev server serves for itself', () => {
    expect(isInternalSource('http://localhost:9090/@vite/client')).toBe(true);
    expect(isInternalSource('__vite-optional-peer-dep:@emotion/is-prop-valid')).toBe(true);
    expect(isInternalSource('http://localhost:9090/src/main.tsx')).toBe(false);
  });
});

describe('fileRows', () => {
  it('groups project files by folder and folds the internal ones at the end', () => {
    const rows = fileRows(urls, options()).map((row) =>
      row.type === 'file' ? row.name : `${row.type}:${'path' in row ? row.path : row.count}`,
    );

    expect(rows).toEqual([
      'folder:src/components',
      'ClipboardButton.tsx',
      'folder:src/components/Form',
      'Contents.tsx',
      'folder:src/pages/auth/sign-in',
      'sign-in.form.tsx',
      'sign-in.schema.ts',
      'internal:2',
    ]);
  });

  it('lists the internal files when opened, and filters by path', () => {
    expect(fileRows(urls, options({ isInternalShown: true })).filter((row) => row.type === 'file')).toHaveLength(7 - 1);
    expect(fileRows(urls, options({ filter: 'SIGN-IN' })).filter((row) => row.type === 'file')).toHaveLength(2);
  });
});

describe('collapsed folders', () => {
  const collapsedFolders = new Set(['src/components']);

  it('keep their header, with the file count, and hide their files', () => {
    const rows = fileRows(urls, options({ collapsedFolders }));
    const header = rows.find((row) => row.type === 'folder' && row.path === 'src/components');

    expect(header).toEqual({ type: 'folder', path: 'src/components', count: 1, isOpen: false });
    expect(rows.some((row) => row.type === 'file' && row.name === 'ClipboardButton.tsx')).toBe(false);
  });

  it('open while filtering, so the matches show', () => {
    const rows = fileRows(urls, options({ collapsedFolders, filter: 'clipboard' }));

    expect(rows.some((row) => row.type === 'file' && row.name === 'ClipboardButton.tsx')).toBe(true);
  });
});

describe('revealing a file', () => {
  const app = 'http://localhost:5173/src/components/Form/Field.tsx';
  const library = 'http://localhost:5173/node_modules/.vite/deps/react.js';
  const sources = new Map([
    [app, {}],
    [library, {}],
  ]);

  it('reveals only files that have a row', () => {
    expect(isListedFile(sources, app)).toBe(true);
    expect(isListedFile(sources, library)).toBe(false);
    expect(isListedFile(sources, 'http://localhost:5173/src/only-on-disk.ts')).toBe(false);
    expect(isListedFile(sources, undefined)).toBe(false);
  });

  it('names the folder its row sits under', () => {
    expect(folderOfFile(app)).toBe('src/components/Form');
  });

  it('tells when the name filter hides it', () => {
    expect(isHiddenByFilter(' field ', app)).toBe(false);
    expect(isHiddenByFilter('button', app)).toBe(true);
  });
});
