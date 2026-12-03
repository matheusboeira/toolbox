import { describe, expect, it } from 'vitest';
import { folderOf, formatBytes } from './format.ts';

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
