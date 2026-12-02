import { type KeyboardEvent, type PointerEvent, useRef } from 'react';
import {
  COLUMN_KEY_STEP,
  type ColumnLimits,
  type ColumnSide,
  clampWidth,
  type DragStart,
  draggedWidth,
} from './column-widths.ts';

export type ColumnHandleProps = {
  label: string;
  side: ColumnSide;
  limits: ColumnLimits;
  width: number;
  onChange: (width: number) => void;
};

export function ColumnHandle({ label, side, limits, width, onChange }: ColumnHandleProps) {
  const dragStart = useRef<DragStart>(undefined);
  const keySteps: Readonly<Record<string, number>> = {
    ArrowLeft: side === 'start' ? -COLUMN_KEY_STEP : COLUMN_KEY_STEP,
    ArrowRight: side === 'start' ? COLUMN_KEY_STEP : -COLUMN_KEY_STEP,
  };

  function grab(event: PointerEvent<HTMLDivElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    dragStart.current = { width, pointerX: event.clientX };
  }

  function follow(event: PointerEvent<HTMLDivElement>) {
    const start = dragStart.current;
    if (start === undefined || !event.currentTarget.hasPointerCapture(event.pointerId)) return;

    onChange(draggedWidth(start, event.clientX, side, limits));
  }

  function step(event: KeyboardEvent<HTMLDivElement>) {
    const move = keySteps[event.key];
    if (move === undefined) return;

    event.preventDefault();
    onChange(clampWidth(width + move, limits));
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: an <hr> can't take focus or pointer drags; WAI-ARIA's window splitter is a focusable separator
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={label}
      aria-valuemin={limits.min}
      aria-valuemax={limits.max}
      aria-valuenow={width}
      onPointerDown={grab}
      onPointerMove={follow}
      onPointerUp={() => {
        dragStart.current = undefined;
      }}
      onKeyDown={step}
      className="group/split flex cursor-col-resize touch-none justify-center outline-none"
    >
      <span className="w-px bg-transparent transition-colors group-hover/split:bg-border group-focus-visible/split:bg-ring group-active/split:bg-primary" />
    </div>
  );
}
