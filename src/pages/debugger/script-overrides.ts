/**
 * `Fetch` patterns treat `*` and `?` as wildcards and `\` as their escape.
 */
export const exactUrlPattern = (url: string): string => url.replace(/[\\*?]/g, '\\$&');

const BASE64_CHUNK = 0x8000;

/**
 * UTF-8 first, since `btoa` only takes Latin-1; in chunks, since spreading a large script overflows the stack.
 */
export function base64Of(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = '';

  for (let start = 0; start < bytes.length; start += BASE64_CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(start, start + BASE64_CHUNK));
  }
  return btoa(binary);
}

export const textOfBase64 = (base64: string): string =>
  new TextDecoder().decode(Uint8Array.from(atob(base64), (character) => character.charCodeAt(0)));

/**
 * Scripts from `eval` or extensions have no URL to resolve a map against; an inline map travels in the script.
 */
export function externalMapUrl(scriptUrl: string, sourceMapUrl: string | undefined): string | undefined {
  if (sourceMapUrl === undefined || sourceMapUrl.startsWith('data:') || !URL.canParse(sourceMapUrl, scriptUrl)) {
    return undefined;
  }
  return new URL(sourceMapUrl, scriptUrl).href;
}
