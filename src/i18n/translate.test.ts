import { describe, expect, it } from 'vitest';
import { errorText, t } from './translate.ts';

describe('t', () => {
  it('reads a message by its dotted key', () => {
    expect(t('search.preview.folder')).toBe('Pasta');
  });

  it('fills placeholders, numbers in the locale', () => {
    expect(t('search.roots.remove', { path: 'C:\\Projects' })).toBe('Remover C:\\Projects');
    expect(t('search.results.elapsed', { milliseconds: 1234 })).toBe('1.234 ms');
  });

  it('picks the plural form, the zero form for 0', () => {
    expect(t('search.results.matches', { count: 0 })).toBe('· 0 ocorrências');
    expect(t('search.results.matches', { count: 1 })).toBe('· 1 ocorrência');
    expect(t('search.results.matches', { count: 2 })).toBe('· 2 ocorrências');
  });
});

describe('errorText', () => {
  it('translates a known error code and falls back for anything else', () => {
    expect(errorText('path-not-found')).toBe('O arquivo não existe mais.');
    expect(errorText(new Error('boom'))).toBe('Algo deu errado.');
  });
});
