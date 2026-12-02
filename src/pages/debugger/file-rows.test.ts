import { describe, expect, it } from 'vitest';
import { fileRows, isInternalSource } from './file-rows.ts';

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
    const rows = fileRows(urls, '', false).map((row) =>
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
    expect(fileRows(urls, '', true).filter((row) => row.type === 'file')).toHaveLength(7 - 1);
    expect(fileRows(urls, 'SIGN-IN', false).filter((row) => row.type === 'file')).toHaveLength(2);
  });
});
