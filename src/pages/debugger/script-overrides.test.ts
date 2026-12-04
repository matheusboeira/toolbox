import { describe, expect, it } from 'vitest';
import { base64Of, exactUrlPattern, externalMapUrl, textOfBase64 } from './script-overrides.ts';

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

  it('comes back whole through textOfBase64, past chunks that split a character', () => {
    const text = `${'é'.repeat(50_001)}x`;

    expect(textOfBase64(base64Of(text))).toBe(text);
  });
});

describe('externalMapUrl', () => {
  it('resolves a map file, and skips inline maps and scripts without a URL', () => {
    expect(externalMapUrl('http://x/src/a.js', 'a.js.map')).toBe('http://x/src/a.js.map');
    expect(externalMapUrl('http://x/src/a.js', 'data:application/json;base64,e30=')).toBeUndefined();
    expect(externalMapUrl('', 'a.js.map')).toBeUndefined();
    expect(externalMapUrl('http://x/src/a.js', undefined)).toBeUndefined();
  });
});
