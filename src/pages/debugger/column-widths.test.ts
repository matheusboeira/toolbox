import { describe, expect, it } from 'vitest';
import { draggedWidth, FILES_COLUMN, SIDEBAR_COLUMN, storedWidth } from './column-widths.ts';

describe('draggedWidth', () => {
  const start = { width: 300, pointerX: 500 };

  it('grows a left column as the handle moves right, and a right column as it moves left', () => {
    expect(draggedWidth(start, 540, 'start', FILES_COLUMN)).toBe(340);
    expect(draggedWidth(start, 540, 'end', SIDEBAR_COLUMN)).toBe(260);
  });

  it('stays within the limits', () => {
    expect(draggedWidth(start, 2000, 'start', FILES_COLUMN)).toBe(FILES_COLUMN.max);
    expect(draggedWidth(start, 2000, 'end', SIDEBAR_COLUMN)).toBe(SIDEBAR_COLUMN.min);
  });
});

describe('storedWidth', () => {
  it('reads a saved width, or falls back to the initial one', () => {
    expect(storedWidth('320', FILES_COLUMN)).toBe(320);
    expect(storedWidth('9999', FILES_COLUMN)).toBe(FILES_COLUMN.max);
    expect(storedWidth('wide', FILES_COLUMN)).toBe(FILES_COLUMN.initial);
    expect(storedWidth(undefined, SIDEBAR_COLUMN)).toBe(SIDEBAR_COLUMN.initial);
  });
});
