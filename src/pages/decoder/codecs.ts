export const DECODINGS = [
  'jwt',
  'gzipBase64',
  'base64',
  'base64Url',
  'url',
  'htmlEntities',
  'hex',
  'unicodeEscapes',
  'jsonString',
  'unixTime',
] as const;

export const ENCODINGS = [
  'base64',
  'base64Url',
  'url',
  'htmlEntities',
  'hex',
  'unicodeEscapes',
  'jsonString',
  'unixTime',
] as const;

const UNIX_SECONDS_DIGITS = 10;
const MILLISECONDS_PER_SECOND = 1000;
const FIRST_PRINTABLE = 0x20;
const LINE_BREAKS_AND_TABS = new Set(['\t', '\n', '\r']);
const GZIP_MAGIC = [0x1f, 0x8b] as const;
const HEX_RADIX = 16;
const DECIMAL_RADIX = 10;
const LAST_CODE_POINT = 0x10ffff;

/**
 * shortcut: only the named entities seen in everyday HTML, add more when a pasted text needs them.
 */
const NAMED_ENTITIES: Readonly<Record<string, string>> = {
  amp: '&',
  lt: '<',
  gt: '>',
  quot: '"',
  apos: "'",
  nbsp: ' ',
};

const HTML_ESCAPES: Readonly<Record<string, string>> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
};

const strictUtf8 = new TextDecoder('utf-8', { fatal: true });

function textOf(bytes: Uint8Array | undefined): string | undefined {
  if (bytes === undefined) return undefined;

  try {
    return strictUtf8.decode(bytes);
  } catch {
    return undefined;
  }
}

const isPrintable = (char: string): boolean =>
  (char.codePointAt(0) ?? 0) >= FIRST_PRINTABLE || LINE_BREAKS_AND_TABS.has(char);

/**
 * Text a person could read: bytes that decode to text with no control characters or replaced bytes in it.
 */
const isReadable = (text: string | undefined): text is string =>
  text !== undefined && text !== '' && !text.includes('�') && [...text].every(isPrintable);

const readable = (text: string | undefined): Decoded | undefined =>
  isReadable(text) ? { kind: 'text', text } : undefined;

function base64Bytes(text: string): Uint8Array<ArrayBuffer> | undefined {
  try {
    return Uint8Array.from(atob(text), (char) => char.charCodeAt(0));
  } catch {
    return undefined;
  }
}

const base64UrlBytes = (text: string): Uint8Array<ArrayBuffer> | undefined =>
  base64Bytes(
    text
      .replaceAll('-', '+')
      .replaceAll('_', '/')
      .padEnd(Math.ceil(text.length / 4) * 4, '='),
  );

const toBase64 = (bytes: Uint8Array): string => btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(''));

const utf8 = (text: string): Uint8Array => new TextEncoder().encode(text);

function parsedJson(text: string | undefined): unknown {
  if (text === undefined) return undefined;

  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

const isObject = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

function decodeJwt(text: string): Decoded | undefined {
  const parts = text.trim().split('.');
  if (parts.length !== 3 || !parts.every((part) => /^[\w-]*$/.test(part))) return undefined;

  const [header, payload] = parts.slice(0, 2).map((part) => parsedJson(textOf(base64UrlBytes(part))));
  if (!isObject(header) || !isObject(payload)) return undefined;

  const { alg } = header;
  const { exp } = payload;

  return {
    kind: 'jwt',
    header: JSON.stringify(header, null, 2),
    payload: JSON.stringify(payload, null, 2),
    algorithm: typeof alg === 'string' ? alg : undefined,
    expiresMs: typeof exp === 'number' ? exp * MILLISECONDS_PER_SECOND : undefined,
  };
}

const base64Text = (text: string): string | undefined => {
  const clean = text.replace(/\s/g, '');

  return /^[A-Za-z0-9+/]{4,}={0,2}$/.test(clean) ? clean : undefined;
};

async function decodeGzipBase64(text: string): Promise<Decoded | undefined> {
  const clean = base64Text(text);
  const bytes = clean === undefined ? undefined : base64Bytes(clean);
  if (bytes === undefined || GZIP_MAGIC.some((magic, index) => bytes[index] !== magic)) return undefined;

  try {
    const unzipped = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
    return readable(textOf(new Uint8Array(await new Response(unzipped).arrayBuffer())));
  } catch {
    return undefined;
  }
}

function decodeBase64(text: string): Decoded | undefined {
  const clean = base64Text(text);

  return clean === undefined ? undefined : readable(textOf(base64Bytes(clean)));
}

function decodeBase64Url(text: string): Decoded | undefined {
  const clean = text.trim();
  if (!/[-_]/.test(clean) || !/^[\w-]+$/.test(clean)) return undefined;

  return readable(textOf(base64UrlBytes(clean)));
}

function decodeUrl(text: string): Decoded | undefined {
  if (!/%[0-9a-f]{2}/i.test(text)) return undefined;

  try {
    return readable(decodeURIComponent(text.replaceAll('+', ' ')));
  } catch {
    return undefined;
  }
}

function entityText(entity: string, name: string): string {
  if (!name.startsWith('#')) return NAMED_ENTITIES[name.toLowerCase()] ?? entity;

  const isHex = /^#x/i.test(name);
  const code = Number.parseInt(name.slice(isHex ? 2 : 1), isHex ? HEX_RADIX : DECIMAL_RADIX);
  return code <= LAST_CODE_POINT ? String.fromCodePoint(code) : entity;
}

function decodeHtmlEntities(text: string): Decoded | undefined {
  const entity = /&(#\d+|#x[0-9a-f]+|[a-z]+);/gi;
  const decoded = text.replace(entity, entityText);

  return decoded === text ? undefined : readable(decoded);
}

function decodeHex(text: string): Decoded | undefined {
  const clean = text.trim().replace(/^0x/i, '').replace(/[\s:]/g, '');
  if (clean.length % 2 !== 0 || !/^[0-9a-f]+$/i.test(clean)) return undefined;

  const bytes = Uint8Array.from(clean.match(/../g) ?? [], (pair) => Number.parseInt(pair, HEX_RADIX));
  return readable(textOf(bytes));
}

const codePointText = (_escape: string, hex: string): string => String.fromCodePoint(Number.parseInt(hex, HEX_RADIX));

function decodeUnicodeEscapes(text: string): Decoded | undefined {
  if (!/\\u[0-9a-f]{4}|\\u\{[0-9a-f]+\}|\\x[0-9a-f]{2}/i.test(text)) return undefined;

  return readable(
    text
      .replace(/\\u\{([0-9a-f]+)\}/gi, codePointText)
      .replace(/\\u([0-9a-f]{4})/gi, codePointText)
      .replace(/\\x([0-9a-f]{2})/gi, codePointText),
  );
}

function decodeJsonString(text: string): Decoded | undefined {
  const trimmed = text.trim();
  const isQuoted = /^".*"$/s.test(trimmed);
  if (!isQuoted && !/\\["\\/bfnrt]/.test(trimmed)) return undefined;

  const value = parsedJson(isQuoted ? trimmed : `"${trimmed}"`);
  return typeof value === 'string' && value !== trimmed ? readable(value) : undefined;
}

function decodeUnixTime(text: string): Decoded | undefined {
  const trimmed = text.trim();
  if (!/^\d{10}(\d{3})?$/.test(trimmed)) return undefined;

  const isSeconds = trimmed.length === UNIX_SECONDS_DIGITS;
  return {
    kind: 'time',
    ms: Number(trimmed) * (isSeconds ? MILLISECONDS_PER_SECOND : 1),
    unit: isSeconds ? 'seconds' : 'milliseconds',
  };
}

const DECODERS: Readonly<Record<Decoding, (text: string) => Decoded | undefined | Promise<Decoded | undefined>>> = {
  jwt: decodeJwt,
  gzipBase64: decodeGzipBase64,
  base64: decodeBase64,
  base64Url: decodeBase64Url,
  url: decodeUrl,
  htmlEntities: decodeHtmlEntities,
  hex: decodeHex,
  unicodeEscapes: decodeUnicodeEscapes,
  jsonString: decodeJsonString,
  unixTime: decodeUnixTime,
};

/**
 * Every format the text decodes from, most likely first.
 */
export async function decodeAll(text: string): Promise<FoundDecoding[]> {
  const results = await Promise.all(
    DECODINGS.map(async (format) => ({ format, decoded: await DECODERS[format](text) })),
  );

  return results.filter((result): result is FoundDecoding => result.decoded !== undefined);
}

/**
 * A date as a person writes it: ISO (2026-12-04, with a time if wanted) or Brazilian (04/12/2026 10:30).
 */
function dateMilliseconds(text: string): number | undefined {
  const brazilian = text.trim().match(/^(\d{2})\/(\d{2})\/(\d{4})(?:\s+(\d{2}:\d{2}(?::\d{2})?))?$/);
  const iso = brazilian ? `${brazilian[3]}-${brazilian[2]}-${brazilian[1]}T${brazilian[4] ?? '00:00'}` : text.trim();
  if (!/^\d{4}-\d{2}-\d{2}([T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:?\d{2})?)?$/.test(iso)) return undefined;

  const milliseconds = Date.parse(iso);
  return Number.isNaN(milliseconds) ? undefined : milliseconds;
}

const ENCODERS: Readonly<Record<Encoding, (text: string) => string | undefined>> = {
  base64: (text) => toBase64(utf8(text)),
  base64Url: (text) => toBase64(utf8(text)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, ''),
  url: (text) => encodeURIComponent(text),
  htmlEntities: (text) =>
    text
      .replace(/[&<>"']/g, (char) => HTML_ESCAPES[char] ?? char)
      .replace(/[\u0080-\u{10ffff}]/gu, (char) => `&#${char.codePointAt(0)};`),
  hex: (text) => Array.from(utf8(text), (byte) => byte.toString(HEX_RADIX).padStart(2, '0')).join(' '),
  unicodeEscapes: (text) =>
    text.replace(/[^ -~\t\n\r]/g, (char) => `\\u${char.charCodeAt(0).toString(HEX_RADIX).padStart(4, '0')}`),
  jsonString: (text) => JSON.stringify(text),
  unixTime: (text) => {
    const milliseconds = dateMilliseconds(text);
    return milliseconds === undefined ? undefined : String(Math.floor(milliseconds / MILLISECONDS_PER_SECOND));
  },
};

/**
 * The text in every format it can be written in.
 */
export function encodeAll(text: string): FoundEncoding[] {
  return ENCODINGS.flatMap((format) => {
    const encoded = ENCODERS[format](text);
    return encoded === undefined ? [] : [{ format, encoded }];
  });
}

/**
 * What to decode next when a result is decoded again: a JWT's payload, a text itself.
 */
export function nextInput(decoded: Decoded): string | undefined {
  if (decoded.kind === 'jwt') return decoded.payload;

  return decoded.kind === 'text' ? decoded.text : undefined;
}

export const utf8Length = (text: string): number => utf8(text).length;

export type Decoding = (typeof DECODINGS)[number];

export type Encoding = (typeof ENCODINGS)[number];

export type Decoded =
  | { kind: 'text'; text: string }
  | { kind: 'jwt'; header: string; payload: string; algorithm: string | undefined; expiresMs: number | undefined }
  | { kind: 'time'; ms: number; unit: 'seconds' | 'milliseconds' };

export type FoundDecoding = { format: Decoding; decoded: Decoded };

export type FoundEncoding = { format: Encoding; encoded: string };
