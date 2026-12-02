import type { KeyboardEvent, PointerEvent, RefObject } from 'react';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { clampSplit, MAX_SPLIT, MIN_SPLIT, SPLIT_KEY_STEP, splitAt } from './split.ts';

export type SplitHandleProps = {
  containerRef: RefObject<HTMLDivElement | null>;
  ratio: number;
  onChange: (ratio: number) => void;
};

const KEY_STEPS: Readonly<Record<string, number>> = { ArrowLeft: -SPLIT_KEY_STEP, ArrowRight: SPLIT_KEY_STEP };

export function SplitHandle({ containerRef, ratio, onChange }: SplitHandleProps) {
  const { t } = useTranslation();

  function follow(event: PointerEvent<HTMLDivElement>) {
    const container = containerRef.current;
    if (container === null || !event.currentTarget.hasPointerCapture(event.pointerId)) return;

    const { left, width } = container.getBoundingClientRect();

    onChange(splitAt(event.clientX, left, width));
  }

  function step(event: KeyboardEvent<HTMLDivElement>) {
    const move = KEY_STEPS[event.key];
    if (move === undefined) return;

    event.preventDefault();
    onChange(clampSplit(ratio + move));
  }

  return (
    // biome-ignore lint/a11y/useSemanticElements: an <hr> can't take focus or pointer drags; WAI-ARIA's window splitter is a focusable separator
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={t('search.split')}
      aria-valuemin={Math.round(MIN_SPLIT * 100)}
      aria-valuemax={Math.round(MAX_SPLIT * 100)}
      aria-valuenow={Math.round(ratio * 100)}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={follow}
      onKeyDown={step}
      className="group/split flex cursor-col-resize touch-none justify-center outline-none max-lg:hidden"
    >
      <span className="w-px bg-transparent transition-colors group-hover/split:bg-border group-focus-visible/split:bg-ring group-active/split:bg-primary" />
    </div>
  );
}
