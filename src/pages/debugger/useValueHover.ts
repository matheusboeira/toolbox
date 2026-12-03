import { type PointerEvent, useRef, useState } from 'react';
import { expressionAt } from './hover-expression.ts';
import type { Variable } from './useDebugger.ts';
import type { VariableActions } from './VariableTree.tsx';

const HOVER_PAUSE_MILLISECONDS = 300;

/**
 * Given only while paused in the file shown, so hovered names are read in the frame they belong to.
 */
export type ValueSource = {
  frameId: string;
  evaluate: (expression: string) => Promise<Variable | undefined>;
  actions: VariableActions;
};

/**
 * `x` and `top` are viewport pixels: the pointer's x and the top of the hovered line.
 */
export type HoveredValue = { frameId: string; variable: Variable; x: number; top: number };

export function useValueHover(valueSource: ValueSource | undefined) {
  const [hovered, setHovered] = useState<HoveredValue>();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const shown = hovered?.frameId === valueSource?.frameId ? hovered : undefined;

  function later(action: () => void) {
    clearTimeout(timer.current);
    timer.current = setTimeout(action, HOVER_PAUSE_MILLISECONDS);
  }

  function hoverText(event: PointerEvent<HTMLElement>, text: string) {
    if (valueSource === undefined) return;

    const { clientX, clientY, currentTarget } = event;
    later(() => {
      const column = columnAt(currentTarget, clientX, clientY);
      const expression = column === undefined ? undefined : expressionAt(text, column);
      if (expression === undefined) return setHovered(undefined);

      const top = currentTarget.getBoundingClientRect().top;
      valueSource
        .evaluate(expression)
        .then((variable) => setHovered(variable && { frameId: valueSource.frameId, variable, x: clientX, top }))
        .catch(() => setHovered(undefined));
    });
  }

  return {
    shown,
    hoverText,
    keep: () => clearTimeout(timer.current),
    leave: () => later(() => setHovered(undefined)),
    close: () => {
      clearTimeout(timer.current);
      setHovered(undefined);
    },
  };
}

/**
 * The caret offset under the pointer, counted in the line element's whole text across its token spans.
 */
export function columnAt(line: HTMLElement, x: number, y: number): number | undefined {
  const caret = document.caretPositionFromPoint(x, y);
  if (caret === null || !line.contains(caret.offsetNode)) return undefined;

  const range = document.createRange();
  range.setStart(line, 0);
  range.setEnd(caret.offsetNode, caret.offset);

  return range.toString().length;
}
