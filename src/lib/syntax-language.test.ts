import { bundledLanguages } from 'shiki/langs';
import { describe, expect, it } from 'vitest';
import { EXTENSION_LANGUAGES, syntaxLanguage } from './syntax-language.ts';

describe('syntaxLanguage', () => {
  it('uses the extension when Shiki knows it', () => {
    expect(syntaxLanguage('App.tsx')).toBe('tsx');
    expect(syntaxLanguage('main.rs')).toBe('rs');
    expect(syntaxLanguage('index.HTML')).toBe('html');
  });

  it('maps Delphi sources to Pascal', () => {
    expect(syntaxLanguage('Unit1.pas')).toBe('pascal');
    expect(syntaxLanguage('Project1.DPR')).toBe('pascal');
  });

  it('leaves plain text and files without extension uncolored', () => {
    expect(syntaxLanguage('notes.txt')).toBeUndefined();
    expect(syntaxLanguage('LICENSE')).toBeUndefined();
  });

  it('only maps to languages Shiki bundles', () => {
    for (const language of Object.values(EXTENSION_LANGUAGES)) {
      expect(Object.hasOwn(bundledLanguages, language)).toBe(true);
    }
  });
});
