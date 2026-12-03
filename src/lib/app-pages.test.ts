import { describe, expect, it } from 'vitest';
import { pageFromHash } from './app-pages.ts';

describe('pageFromHash', () => {
  it('opens the page the hash names', () => {
    expect(pageFromHash('#json')).toBe('json');
  });

  it('opens the debugger for an empty or unknown hash', () => {
    expect(pageFromHash('')).toBe('debugger');
    expect(pageFromHash('#nowhere')).toBe('debugger');
  });
});
