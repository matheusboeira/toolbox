import type { KeyboardEvent, PointerEvent, RefObject } from 'react';
import { clampShare, SHARE_KEY_STEP, shareAt } from './breakpoint-groups.ts';

export type RowHandleProps = {
  label: string;
  containerRef: RefObject<HTMLElement | null>;
  share: number;
  limits: { min: number; max: number };
  onChange: (share: number) => void;
};

const KEY_STEPS: Readonly<Record<string, number>> = { ArrowUp: SHARE_KEY_STEP, ArrowDown: -SHARE_KEY_STEP };

/**
 * Resizes the area below it, as a share of `containerRef`'s height.
 */
export function RowHandle({ label, containerRef, share, limits, onChange }: RowHandleProps) {
  function follow(event: PointerEvent<HTMLDivElement>) {
    const container = containerRef.current;
    if (container === null || !event.currentTarget.hasPointerCapture(event.pointerId)) return;

    const { bottom, height } = container.getBoundingClientRect();

    onChange(shareAt(event.clientY, bottom, height));
  }

  function step(event: KeyboardEvent<HTMLDivElement>) {
    const move = KEY_STEPS[event.key];
    if (move === undefined) return;

    event.preventDefault();
    onChange(clampShare(share + move));
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: an <hr> can't take focus or pointer drags; WAI-ARIA's window splitter is a focusable separator
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="horizontal"
      aria-label={label}
      aria-valuemin={Math.round(limits.min * 100)}
      aria-valuemax={Math.round(limits.max * 100)}
      aria-valuenow={Math.round(share * 100)}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={follow}
      onKeyDown={step}
      className="group/split flex h-2 shrink-0 cursor-row-resize touch-none items-center outline-none"
    >
      <span className="h-px w-full bg-border transition-colors group-hover/split:bg-ring group-focus-visible/split:bg-ring group-active/split:bg-primary" />
    </div>
  );
}
