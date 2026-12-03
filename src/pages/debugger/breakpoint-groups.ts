import { type Breakpoint, pathOf, type Source } from './scripts.ts';

/**
 * `preview` is the line without its indentation, empty while the file is not loaded.
 */
export type BreakpointRow = { breakpoint: Breakpoint; preview: string };

export type BreakpointGroup = { sourceUrl: string; name: string; folder: string; rows: BreakpointRow[] };

/**
 * Share of the debug panel's height the breakpoints take; at most half, so the stack and variables keep the rest.
 */
export const BREAKPOINTS_SHARE = { min: 0.15, max: 0.5, initial: 0.3 } as const;

export const SHARE_KEY_STEP = 0.02;

export function breakpointGroups(
  breakpoints: readonly Breakpoint[],
  sources: ReadonlyMap<string, Source>,
): BreakpointGroup[] {
  const groups = new Map<string, BreakpointGroup>();
  const sorted = breakpoints.toSorted(
    (left, right) => pathOf(left.sourceUrl).localeCompare(pathOf(right.sourceUrl)) || left.line - right.line,
  );

  for (const breakpoint of sorted) {
    const group = groups.get(breakpoint.sourceUrl) ?? groupOf(breakpoint.sourceUrl);
    const preview = sources.get(breakpoint.sourceUrl)?.lines[breakpoint.line]?.trim() ?? '';

    group.rows.push({ breakpoint, preview });
    groups.set(breakpoint.sourceUrl, group);
  }

  return [...groups.values()];
}

function groupOf(sourceUrl: string): BreakpointGroup {
  const path = pathOf(sourceUrl).replace(/^\//, '');
  const cut = path.lastIndexOf('/') + 1;

  return { sourceUrl, name: path.slice(cut), folder: path.slice(0, cut), rows: [] };
}

export const clampShare = (share: number): number =>
  Math.min(BREAKPOINTS_SHARE.max, Math.max(BREAKPOINTS_SHARE.min, share));

/**
 * The breakpoints sit at the foot, so dragging the handle up makes them taller.
 */
export function shareAt(pointerY: number, bottom: number, height: number): number {
  if (height <= 0) return BREAKPOINTS_SHARE.initial;

  return clampShare((bottom - pointerY) / height);
}

export function storedShare(saved: string | undefined): number {
  const share = Number(saved);

  return saved === undefined || Number.isNaN(share) ? BREAKPOINTS_SHARE.initial : clampShare(share);
}
