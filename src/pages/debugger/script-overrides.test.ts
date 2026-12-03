import { describe, expect, it } from 'vitest';
import { base64Of, exactUrlPattern } from './script-overrides.ts';

describe('exactUrlPattern', () => {
  it('escapes the wildcards so only this URL matches', () => {
    expect(exactUrlPattern('http://x/a.ts?t=1*2')).toBe('http://x/a.ts\\?t=1\\*2');
  });
});

describe('base64Of', () => {
  it('encodes UTF-8 text, also past one chunk', () => {
    expect(atob(base64Of('olá'))).toBe('olÃ¡');

    const long = 'x'.repeat(100_000);
    expect(atob(base64Of(long))).toBe(long);
  });
});
