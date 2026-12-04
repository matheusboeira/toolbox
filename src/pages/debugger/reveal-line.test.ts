import { describe, expect, it, vi } from 'vitest';
import { type LineView, scrollLineIntoView } from './reveal-line.ts';

const LINE_HEIGHT = 20;

const viewAt = (scrollOffset: number): LineView => ({
  scrollOffset,
  viewportSize: 200,
  getItemOffset: (index) => index * LINE_HEIGHT,
  getItemSize: () => LINE_HEIGHT,
  scrollToIndex: vi.fn(),
});

describe('scrollLineIntoView', () => {
  it('leaves the scroll alone when the line is in view', () => {
    const view = viewAt(100);
    scrollLineIntoView(view, 10);

    expect(view.scrollToIndex).not.toHaveBeenCalled();
  });

  it('centers a line off screen or on its edge', () => {
    const below = viewAt(100);
    const onEdge = viewAt(100);
    scrollLineIntoView(below, 40);
    scrollLineIntoView(onEdge, 5);

    expect(below.scrollToIndex).toHaveBeenCalledWith(40, { align: 'center' });
    expect(onEdge.scrollToIndex).toHaveBeenCalledWith(5, { align: 'center' });
  });
});
