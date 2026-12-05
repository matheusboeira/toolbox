import { describe, expect, it } from 'vitest';
import { folderOf, formatBytes, formatRelative } from './format.ts';

describe('formatBytes', () => {
  it('picks the unit that keeps the number short', () => {
    expect(formatBytes(127)).toBe('127 B');
    expect(formatBytes(2867)).toMatch(/^2[.,]8 kB$/);
    expect(formatBytes(190_840_832)).toBe('182 MB');
  });
});

describe('folderOf', () => {
  it('drops the file name', () => {
    expect(folderOf('C:\\Projects\\app\\main.rs')).toBe('C:\\Projects\\app');
  });
});

describe('formatRelative', () => {
  const now = Date.UTC(2026, 11, 4, 12);

  it('says the distance in its largest whole unit', () => {
    expect(formatRelative(now - 2.5 * 3_600_000, now, 'pt-BR')).toBe('há 2 horas');
    expect(formatRelative(now + 41 * 86_400_000, now, 'pt-BR')).toBe('em 41 dias');
    expect(formatRelative(now - 10_000, now, 'pt-BR')).toBe('há 10 segundos');
    expect(formatRelative(now, now, 'pt-BR')).toBe('agora');
  });
});
