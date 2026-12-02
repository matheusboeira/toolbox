import { describe, expect, it } from 'vitest';
import { type PausedAt, type StepStart, shouldStepAgain } from './stepping.ts';

const START: StepStart = { kind: 'stepOver', sourceUrl: 'Login.tsx', line: 10, depth: 3, repeats: 0 };

const sameLine: PausedAt = { sourceUrl: 'Login.tsx', line: 10, depth: 3, hasHitBreakpoint: false };

describe('shouldStepAgain', () => {
  it('steps again while still on the same original line of the same function', () => {
    expect(shouldStepAgain(START, sameLine)).toBe(true);
  });

  it('stops on a new line, in another function or file, or at a breakpoint', () => {
    expect(shouldStepAgain(START, { ...sameLine, line: 11 })).toBe(false);
    expect(shouldStepAgain(START, { ...sameLine, depth: 4 })).toBe(false);
    expect(shouldStepAgain(START, { ...sameLine, sourceUrl: 'App.tsx' })).toBe(false);
    expect(shouldStepAgain(START, { ...sameLine, hasHitBreakpoint: true })).toBe(false);
  });

  it('gives up after many repeats', () => {
    expect(shouldStepAgain({ ...START, repeats: 50 }, sameLine)).toBe(false);
  });
});
