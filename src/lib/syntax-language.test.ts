import { readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { EXTENSION_LANGUAGES, SYNTAX_LANGUAGES, syntaxLanguage } from './syntax-language.ts';

describe('syntaxLanguage', () => {
  it('picks the grammar for the extension, in any letter case', () => {
    expect(syntaxLanguage('App.tsx')).toBe('tsx');
    expect(syntaxLanguage('main.rs')).toBe('rust');
    expect(syntaxLanguage('Program.cs')).toBe('csharp');
    expect(syntaxLanguage('engine.hpp')).toBe('cpp');
    expect(syntaxLanguage('index.HTML')).toBe('html');
  });

  it('maps Delphi sources to Pascal and Delphi projects to XML', () => {
    expect(syntaxLanguage('Unit1.pas')).toBe('pascal');
    expect(syntaxLanguage('Project1.DPR')).toBe('pascal');
    expect(syntaxLanguage('Project1.dproj')).toBe('xml');
  });

  it('leaves plain text and files without extension uncolored', () => {
    expect(syntaxLanguage('notes.txt')).toBeUndefined();
    expect(syntaxLanguage('LICENSE')).toBeUndefined();
  });

  it('has a grammar and a highlight query for every language', () => {
    const files = readdirSync(new URL('./grammars', import.meta.url));

    for (const language of [...SYNTAX_LANGUAGES, ...Object.values(EXTENSION_LANGUAGES)]) {
      expect(files).toContain(`${language}.wasm`);
      expect(files).toContain(`${language}.scm`);
    }
  });
});
