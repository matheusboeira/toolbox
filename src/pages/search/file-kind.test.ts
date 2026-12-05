import { describe, expect, it } from 'vitest';
import { extensionOf, fileKindOf } from './file-kind.ts';

describe('fileKindOf', () => {
  it('tells the kind by the extension, ignoring case', () => {
    expect(fileKindOf('Setup.EXE')).toBe('app');
    expect(fileKindOf('contrato.pdf')).toBe('document');
    expect(fileKindOf('uPedido.pas')).toBe('code');
    expect(fileKindOf('backup.tar.gz')).toBe('archive');
    expect(fileKindOf('logo.png')).toBe('media');
    expect(fileKindOf('README')).toBe('other');
  });

  it('takes the first kind for an extension in two lists', () => {
    expect(fileKindOf('build.bat')).toBe('app');
    expect(fileKindOf('notes.md')).toBe('document');
  });
});

describe('extensionOf', () => {
  it('is the text after the last dot, a dotfile included', () => {
    expect(extensionOf('vitest.setup.ts')).toBe('ts');
    expect(extensionOf('.gitignore')).toBe('gitignore');
    expect(extensionOf('Makefile')).toBe('');
  });
});
