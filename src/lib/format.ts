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

const RELATIVE_UNITS = [
  { unit: 'day', milliseconds: 86_400_000 },
  { unit: 'hour', milliseconds: 3_600_000 },
  { unit: 'minute', milliseconds: 60_000 },
  { unit: 'second', milliseconds: 1000 },
] as const;

/**
 * How long ago or ahead, in the largest whole unit: "há 2 horas", "em 41 dias", "agora".
 */
export function formatRelative(milliseconds: number, now: number, locale: string): string {
  const distance = milliseconds - now;
  const { unit, milliseconds: size } =
    RELATIVE_UNITS.find((candidate) => Math.abs(distance) >= candidate.milliseconds) ?? RELATIVE_UNITS[3];

  return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(Math.trunc(distance / size), unit);
}

export function folderOf(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf('\\'), 0));
}
