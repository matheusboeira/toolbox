import type { RemoteValue } from './scripts.ts';

/**
 * The parts of the Chrome DevTools Protocol this page reads; lines and columns count from 0.
 */
export type TargetInfo = { targetId: string; type: string; title: string; url: string };

export type ScriptParsed = { scriptId: string; url: string; sourceMapURL?: string };

export type Scope = { type: string; object: { objectId?: string } };

export type CallFrame = {
  callFrameId: string;
  functionName: string;
  url: string;
  location: { scriptId: string; lineNumber: number; columnNumber?: number };
  scopeChain: Scope[];
};

export type Paused = { callFrames: CallFrame[]; reason: string; hitBreakpoints?: string[] };

export type PropertyDescriptor = { name: string; value?: RemoteValue };

export type EvaluateResult = { result: RemoteValue };
