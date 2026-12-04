import type { VirtualizerHandle } from 'virtua';

export type LineView = Pick<
  VirtualizerHandle,
  'scrollOffset' | 'viewportSize' | 'getItemOffset' | 'getItemSize' | 'scrollToIndex'
>;

/**
 * A line already in view, a line clear of either edge, stays put, as stepping in an editor does; any other is
 * centered.
 */
export function scrollLineIntoView(view: LineView, line: number): void {
  const margin = view.getItemSize(line);
  const top = view.getItemOffset(line);
  const isInView = top - margin >= view.scrollOffset && top + 2 * margin <= view.scrollOffset + view.viewportSize;

  if (!isInView) view.scrollToIndex(line, { align: 'center' });
}
