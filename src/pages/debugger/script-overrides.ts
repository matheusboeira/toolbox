/**
 * `Fetch` patterns treat `*` and `?` as wildcards and `\` as their escape.
 */
export const exactUrlPattern = (url: string): string => url.replace(/[\\*?]/g, '\\$&');

/**
 * A multiple of 3 bytes, so each chunk's base64 has no padding and the chunks join into one.
 */
const BASE64_CHUNK_BYTES = 3 * 10_000;

/**
 * UTF-8 first, since `btoa` only takes Latin-1; in chunks, since spreading a large script overflows the stack and
 * one Latin-1 copy of it would cost as much memory again.
 */
export function base64Of(text: string): string {
  const bytes = new TextEncoder().encode(text);
  const pieces: string[] = [];

  for (let start = 0; start < bytes.length; start += BASE64_CHUNK_BYTES) {
    pieces.push(btoa(String.fromCharCode(...bytes.subarray(start, start + BASE64_CHUNK_BYTES))));
  }
  return pieces.join('');
}

export function textOfBase64(base64: string): string {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);

  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return new TextDecoder().decode(bytes);
}

/**
 * Scripts from `eval` or extensions have no URL to resolve a map against; an inline map travels in the script.
 */
export function externalMapUrl(scriptUrl: string, sourceMapUrl: string | undefined): string | undefined {
  if (sourceMapUrl === undefined || sourceMapUrl.startsWith('data:') || !URL.canParse(sourceMapUrl, scriptUrl)) {
    return undefined;
  }
  return new URL(sourceMapUrl, scriptUrl).href;
}
