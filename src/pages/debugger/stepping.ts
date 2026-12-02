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

export const PAUSE_REASONS = ['breakpoint', 'exception', 'step', 'pause'] as const;

export type PauseReason = (typeof PAUSE_REASONS)[number];

const EXCEPTION_REASONS = ['exception', 'promiseRejection', 'assert'];

/**
 * `lastCommand` is what the user last asked the browser to do; the browser itself only says `other` for most pauses.
 */
export function pauseReasonOf(reason: string, hasHitBreakpoint: boolean, lastCommand: string | undefined): PauseReason {
  if (hasHitBreakpoint) return 'breakpoint';
  if (EXCEPTION_REASONS.includes(reason)) return 'exception';
  if (lastCommand !== undefined && lastCommand !== 'resume' && lastCommand !== 'pause') return 'step';

  return 'pause';
}
