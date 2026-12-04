import { describe, expect, it } from 'vitest';
import { pageFromHash, pageShortcut, shortcutPage } from './app-pages.ts';

describe('pageFromHash', () => {
  it('opens the page the hash names', () => {
    expect(pageFromHash('#json')).toBe('json');
  });

  it('opens the debugger for an empty or unknown hash', () => {
    expect(pageFromHash('')).toBe('debugger');
    expect(pageFromHash('#nowhere')).toBe('debugger');
  });
});

const keys = (key: string, modifiers: { shiftKey?: boolean; altKey?: boolean } = {}) => ({
  ctrlKey: true,
  shiftKey: false,
  altKey: false,
  key,
  ...modifiers,
});

describe('shortcutPage', () => {
  it('opens the page in the place of the digit', () => {
    expect(shortcutPage(keys('1'))).toBe('debugger');
    expect(shortcutPage(keys('3'))).toBe('json');
  });

  it('ignores a digit with no page, zero, letters and other modifiers', () => {
    expect(shortcutPage(keys('9'))).toBeUndefined();
    expect(shortcutPage(keys('0'))).toBeUndefined();
    expect(shortcutPage(keys('k'))).toBeUndefined();
    expect(shortcutPage(keys('1', { shiftKey: true }))).toBeUndefined();
    expect(shortcutPage({ ...keys('1'), ctrlKey: false })).toBeUndefined();
  });
});

describe('pageShortcut', () => {
  it('names the shortcut of a page', () => {
    expect(pageShortcut('search')).toBe('Ctrl+2');
  });
});
