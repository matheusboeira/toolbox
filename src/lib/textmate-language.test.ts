import { describe, expect, it } from 'vitest';
import { colorTextMateLines } from './textmate-highlighter.ts';
import { textMateLanguage } from './textmate-language.ts';

describe('textMateLanguage', () => {
  it('names the Shiki grammar by the extension or by an alias for it', () => {
    expect(textMateLanguage('settings.INI')).toBe('ini');
    expect(textMateLanguage('nginx.conf')).toBe('ini');
    expect(textMateLanguage('.env')).toBe('dotenv');
    expect(textMateLanguage('README.md')).toBe('md');
    expect(textMateLanguage('schema.sql')).toBe('sql');
  });

  it('leaves files Shiki has no grammar for uncolored', () => {
    expect(textMateLanguage('notes.txt')).toBeUndefined();
    expect(textMateLanguage('LICENSE')).toBeUndefined();
  });
});

describe('colorTextMateLines', () => {
  it('colors with the GitHub themes in the variables the tree-sitter colors use', async () => {
    const [line] = await colorTextMateLines('[server]', 'ini');
    const colored = line?.find((token) => token.content.includes('server'));

    expect(colored?.style?.['--syntax-light']).toMatch(/^#/);
    expect(colored?.style?.['--syntax-dark']).toMatch(/^#/);
  });

  it('leaves plain text in the app text color', async () => {
    const [line] = await colorTextMateLines('SELECT id FROM users', 'sql');

    expect(line?.find((token) => token.content.includes('id'))?.style).toBeUndefined();
  });
});
