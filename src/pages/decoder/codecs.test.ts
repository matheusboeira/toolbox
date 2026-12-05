import { gzipSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import { decodeAll, encodeAll, nextInput } from './codecs.ts';

const formats = async (text: string) => (await decodeAll(text)).map((found) => found.format);

async function decodedText(text: string, format: string) {
  const decoded = (await decodeAll(text)).find((found) => found.format === format)?.decoded;

  return decoded === undefined ? undefined : nextInput(decoded);
}

const encoded = (text: string, format: string) => encodeAll(text).find((found) => found.format === format)?.encoded;

describe('decodeAll', () => {
  it('reads Base64 into UTF-8 text, and nothing else from it', async () => {
    expect(await decodedText('T2zDoSwgbXVuZG8=', 'base64')).toBe('Olá, mundo');
    expect(await formats('T2zDoSwgbXVuZG8=')).toEqual(['base64']);
  });

  it('skips Base64 whose bytes are not readable text', async () => {
    expect(await formats('AAECAwQF')).toEqual([]);
  });

  it('reads Base64URL only when it has its own - or _', async () => {
    expect(await decodedText('Pz8_Pj4-', 'base64Url')).toBe('???>>>');
    expect(await formats('aGVsbG8')).not.toContain('base64Url');
  });

  it('opens a JWT without checking its signature', async () => {
    const header = Buffer.from('{"alg":"HS256"}').toString('base64url');
    const payload = Buffer.from('{"sub":"42","exp":1800000000}').toString('base64url');
    const [found] = await decodeAll(`${header}.${payload}.signature`);

    expect(found?.format).toBe('jwt');
    expect(found?.decoded).toMatchObject({ kind: 'jwt', algorithm: 'HS256', expiresMs: 1_800_000_000_000 });
    expect(found && nextInput(found.decoded)).toBe('{\n  "sub": "42",\n  "exp": 1800000000\n}');
  });

  it('unzips gzip sent as Base64', async () => {
    const zipped = gzipSync('texto comprimido').toString('base64');

    expect(await decodedText(zipped, 'gzipBase64')).toBe('texto comprimido');
  });

  it('reads %XX and + in URLs', async () => {
    expect(await decodedText('caf%C3%A9+e+p%C3%A3o', 'url')).toBe('café e pão');
  });

  it('reads named, decimal and hex HTML entities, leaving unknown ones', async () => {
    expect(await decodedText('&lt;b&gt; caf&#233; &#x2764; &foo;', 'htmlEntities')).toBe('<b> café ❤ &foo;');
  });

  it('reads hex bytes with or without spaces, 0x or colons', async () => {
    expect(await decodedText('0x4f6cc3a1', 'hex')).toBe('Olá');
    expect(await decodedText('4f:6c c3 a1', 'hex')).toBe('Olá');
  });

  it('reads \\u, \\u{} and \\x escapes', async () => {
    expect(await decodedText('caf\\u00e9 \\u{1F600} \\x41', 'unicodeEscapes')).toBe('café 😀 A');
  });

  it('reads a JSON string, quoted or not', async () => {
    expect(await decodedText('"linha\\num"', 'jsonString')).toBe('linha\num');
    expect(await decodedText('diz \\"oi\\"', 'jsonString')).toBe('diz "oi"');
  });

  it('reads Unix time in seconds and in milliseconds', async () => {
    const [seconds] = await decodeAll('1800000000');
    const [milliseconds] = await decodeAll('1800000000000');

    expect(seconds?.decoded).toEqual({ kind: 'time', ms: 1_800_000_000_000, unit: 'seconds' });
    expect(milliseconds?.decoded).toEqual({ kind: 'time', ms: 1_800_000_000_000, unit: 'milliseconds' });
  });

  it('finds nothing in plain text', async () => {
    expect(await formats('só um texto comum')).toEqual([]);
  });
});

describe('encodeAll', () => {
  it('writes the text in every format, reversible by decodeAll', async () => {
    const text = '??? Olá, mundo & café <3';

    for (const { format, encoded: written } of encodeAll(text)) {
      expect(await decodedText(written, format)).toBe(text);
    }
  });

  it('writes Base64URL without padding and hex as spaced bytes', () => {
    expect(encoded('??>', 'base64Url')).toBe('Pz8-');
    expect(encoded('Olá', 'hex')).toBe('4f 6c c3 a1');
  });

  it('writes Unix time only for a real date', () => {
    expect(encoded('2027-01-15T00:00:00Z', 'unixTime')).toBe('1799971200');
    expect(encoded('15/01/2027', 'unixTime')).toBe(String(Date.parse('2027-01-15T00:00') / 1000));
    expect(encoded('Olá, mundo & café <3', 'unixTime')).toBeUndefined();
  });
});
