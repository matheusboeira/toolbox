import { describe, expect, it } from 'vitest';
import { pageFromHash } from './app-pages.ts';

describe('pageFromHash', () => {
  it('opens the page the hash names', () => {
    expect(pageFromHash('#ports')).toBe('ports');
  });

  it('opens the search for an empty or unknown hash', () => {
    expect(pageFromHash('')).toBe('search');
    expect(pageFromHash('#nowhere')).toBe('search');
  });
});
