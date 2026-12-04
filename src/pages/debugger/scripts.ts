import { decodeMappings, generatedPosition, type Mapping, originalPosition, type Position } from './source-map.ts';

/**
 * A script the page runs; `mappings` is decoded on first use, since most scripts are never paused in.
 */
export type LoadedScript = {
  scriptId: string;
  url: string;
  sources: string[];
  encodedMappings: string | undefined;
  mappings?: Mapping[];
};

/**
 * `sourceIndex` is undefined for a script without a source map, whose lines are the generated ones.
 */
export type Source = { url: string; scriptId: string; sourceIndex: number | undefined; lines: string[] };

/**
 * A file read from disk has no script to edit until the page loads it.
 */
export const isReadOnlySource = (source: Source): boolean => source.scriptId === '';

export type SourceLine = { sourceUrl: string; line: number };

export type BreakpointTarget = { urlRegex: string; lineNumber: number; columnNumber: number; line: number };

export type RemoteValue = {
  type: string;
  subtype?: string;
  value?: unknown;
  description?: string;
  objectId?: string;
  unserializableValue?: string;
};

/**
 * `line` counts from 0, in the original source. A breakpoint saved before it could be turned off has no `isOn`.
 */
/**
 * A breakpoint with a `condition` pauses only when it is true; one with a `logMessage` never pauses and writes the
 * message, a list of expressions as `console.log` takes them, to the page's console.
 */
export type Breakpoint = { sourceUrl: string; line: number; isOn?: boolean; condition?: string; logMessage?: string };

export const BREAKPOINT_RULES = ['condition', 'logMessage'] as const;

/**
 * The condition the browser evaluates, as its own tools build a logpoint: log, then answer false to keep running.
 */
export function breakpointCondition({ condition, logMessage }: Breakpoint): string | undefined {
  if (logMessage !== undefined) return `console.log(${logMessage}), false`;
  return condition;
}

/**
 * A breakpoint holds one rule at a time; empty text leaves it a plain breakpoint.
 */
export function withBreakpointRule(breakpoint: Breakpoint, rule: BreakpointRule, text: string): Breakpoint {
  const { condition: _condition, logMessage: _logMessage, ...plain } = breakpoint;
  const trimmed = text.trim();

  return trimmed === '' ? plain : { ...plain, [rule]: trimmed };
}

export const ruleOf = (breakpoint: Breakpoint): BreakpointRule | undefined =>
  BREAKPOINT_RULES.find((rule) => breakpoint[rule] !== undefined);

export const isBreakpointOn = (breakpoint: Breakpoint): boolean => breakpoint.isOn !== false;

export const breakpointKey = ({ sourceUrl, line }: Breakpoint): string => `${line}@${sourceUrl}`;

export function isBreakpoint(value: unknown): value is Breakpoint {
  return (
    typeof value === 'object' &&
    value !== null &&
    'sourceUrl' in value &&
    typeof value.sourceUrl === 'string' &&
    'line' in value &&
    Number.isInteger(value.line)
  );
}

/**
 * Only objects open up: `null` is an object too, but has nothing inside.
 */
export const isExpandable = (remote: RemoteValue | undefined): boolean =>
  remote?.type === 'object' && remote.subtype !== 'null' && remote.objectId !== undefined;

export function mappingsOf(script: LoadedScript): Mapping[] {
  script.mappings ??= decodeMappings(script.encodedMappings ?? '');

  return script.mappings;
}

export function sourceLine(script: LoadedScript, generated: Position): SourceLine {
  const mapping = script.encodedMappings === undefined ? undefined : originalPosition(mappingsOf(script), generated);
  const sourceUrl = mapping === undefined ? undefined : script.sources[mapping.sourceIndex];

  if (mapping === undefined || sourceUrl === undefined) return { sourceUrl: script.url, line: generated.line };

  return { sourceUrl, line: mapping.originalLine };
}

/**
 * Matches the script with any query, since dev servers add `?t=` when a module is reloaded.
 */
export function scriptUrlPattern(url: string): string {
  const withoutQuery = url.replace(/[?#].*$/, '');

  return `^${withoutQuery.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}([?#].*)?$`;
}

export function breakpointTarget(script: LoadedScript, source: Source, line: number): BreakpointTarget | undefined {
  const urlRegex = scriptUrlPattern(script.url);

  if (source.sourceIndex === undefined) return { urlRegex, lineNumber: line, columnNumber: 0, line };

  const mapping = generatedPosition(mappingsOf(script), source.sourceIndex, line);

  if (mapping === undefined) return undefined;

  return {
    urlRegex,
    lineNumber: mapping.generatedLine,
    columnNumber: mapping.generatedColumn,
    line: mapping.originalLine,
  };
}

export function describeValue(remote: RemoteValue | undefined): string {
  if (remote === undefined) return '';
  if (remote.type === 'string') return JSON.stringify(remote.value);

  return remote.description ?? String(remote.value);
}

export function pathOf(url: string): string {
  try {
    return decodeURIComponent(new URL(url).pathname);
  } catch (error) {
    if (error instanceof URIError || error instanceof TypeError) return url;
    throw error;
  }
}

export const isLibrarySource = (url: string): boolean => url.includes('/node_modules/');

export function sourceLines(script: LoadedScript, contents: readonly (string | null)[] | undefined): Source[] {
  return script.sources.flatMap((url, sourceIndex) => {
    const content = contents?.[sourceIndex];

    if (typeof content !== 'string') return [];

    return [{ url, scriptId: script.scriptId, sourceIndex, lines: content.split(/\r?\n/) }];
  });
}

export type BreakpointRule = (typeof BREAKPOINT_RULES)[number];

/**
 * The breakpoint whose rule is being written, by its key.
 */
export type RuleEditing = { key: string; rule: BreakpointRule };
