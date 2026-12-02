/**
 * Storage access throws a SecurityError when the browser blocks it; a choice then just isn't remembered.
 */
function storage(): Storage | undefined {
  try {
    return window.localStorage;
  } catch (error) {
    if (error instanceof DOMException) return undefined;
    throw error;
  }
}

export function readStored(key: string): string | undefined {
  return storage()?.getItem(key) ?? undefined;
}

export function writeStored(key: string, value: string): void {
  storage()?.setItem(key, value);
}
