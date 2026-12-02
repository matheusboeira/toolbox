/**
 * Bundled code puts several generated statements on one original line; past this many, stop anyway.
 */
const MAX_REPEATED_STEPS = 50;

export type StepStart = {
  kind: 'stepOver' | 'stepInto';
  sourceUrl: string;
  line: number;
  depth: number;
  repeats: number;
};

export type PausedAt = { sourceUrl: string; line: number; depth: number; hasHitBreakpoint: boolean };

/**
 * F10 and F11 move by original line: a pause on the line the step started from, in the same function, steps again.
 */
export function shouldStepAgain(start: StepStart, pausedAt: PausedAt): boolean {
  return (
    !pausedAt.hasHitBreakpoint &&
    start.repeats < MAX_REPEATED_STEPS &&
    pausedAt.sourceUrl === start.sourceUrl &&
    pausedAt.line === start.line &&
    pausedAt.depth === start.depth
  );
}
