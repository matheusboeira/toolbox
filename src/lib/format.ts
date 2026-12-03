/**
 * Symbols, not Intl's unit names, so bytes read "127 B" like the larger sizes.
 */
const BYTE_UNITS = ['B', 'kB', 'MB', 'GB'] as const;

const BYTES_PER_UNIT = 1024;

export function formatBytes(bytes: number): string {
  const exponent = Math.min(Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(BYTES_PER_UNIT)), BYTE_UNITS.length - 1);
  const value = bytes / BYTES_PER_UNIT ** exponent;

  const number = new Intl.NumberFormat(undefined, {
    maximumFractionDigits: value < 10 && exponent > 0 ? 1 : 0,
  }).format(value);

  return `${number} ${BYTE_UNITS[exponent]}`;
}

export function formatDate(milliseconds: number): string {
  return new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' }).format(milliseconds);
}

export function folderOf(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf('\\'), 0));
}
