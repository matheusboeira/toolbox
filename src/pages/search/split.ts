export const DEFAULT_SPLIT = 0.47;

export const MIN_SPLIT = 0.25;

export const MAX_SPLIT = 0.75;

export const SPLIT_KEY_STEP = 0.02;

export const clampSplit = (ratio: number): number => Math.min(MAX_SPLIT, Math.max(MIN_SPLIT, ratio));

export function splitAt(pointerX: number, left: number, width: number): number {
  if (width <= 0) return DEFAULT_SPLIT;

  return clampSplit((pointerX - left) / width);
}

export function storedSplit(saved: string | undefined): number {
  const ratio = Number(saved);

  return saved === undefined || Number.isNaN(ratio) ? DEFAULT_SPLIT : clampSplit(ratio);
}
