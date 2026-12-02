/**
 * Widths in CSS pixels; the code column takes whatever is left.
 */
export type ColumnLimits = { min: number; max: number; initial: number };

export const FILES_COLUMN: ColumnLimits = { min: 160, max: 480, initial: 256 };

export const SIDEBAR_COLUMN: ColumnLimits = { min: 200, max: 560, initial: 288 };

export const COLUMN_KEY_STEP = 16;

/**
 * `start` columns sit left of their handle and grow as it moves right; `end` columns grow as it moves left.
 */
export type ColumnSide = 'start' | 'end';

export type DragStart = { width: number; pointerX: number };

export const clampWidth = (width: number, limits: ColumnLimits): number =>
  Math.round(Math.min(limits.max, Math.max(limits.min, width)));

export function storedWidth(saved: string | undefined, limits: ColumnLimits): number {
  const width = Number(saved);

  return saved === undefined || Number.isNaN(width) ? limits.initial : clampWidth(width, limits);
}

export function draggedWidth(start: DragStart, pointerX: number, side: ColumnSide, limits: ColumnLimits): number {
  const moved = pointerX - start.pointerX;

  return clampWidth(start.width + (side === 'start' ? moved : -moved), limits);
}
