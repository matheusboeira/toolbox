export const TAB_SIZE = 4;

export function widestLine(lines: readonly string[]): number {
  return lines.reduce((widest, line) => {
    const tabs = line.split('\t').length - 1;

    return Math.max(widest, line.length + tabs * (TAB_SIZE - 1));
  }, 0);
}
