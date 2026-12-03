import { describeValue, type RemoteValue } from './scripts.ts';

/**
 * `command` is what the user ran from the panel and `result` what it gave back.
 */
export const LOG_LEVELS = ['error', 'warning', 'info', 'log', 'debug', 'command', 'result'] as const;

export const CONSOLE_METHODS = ['Runtime.consoleAPICalled', 'Runtime.exceptionThrown', 'Log.entryAdded'] as const;

export const MAX_LOG_ENTRIES = 2000;

/**
 * Where the browser says a message came from, a line of the script it ran (from 0).
 */
export type LogPlace = { scriptId: string | undefined; url: string; line: number; column: number };

export type LogEntry = {
  id: number;
  level: LogLevel;
  text: string;
  place: LogPlace | undefined;
  timestamp: number;
};

type StackTrace = { callFrames: { scriptId: string; url: string; lineNumber: number; columnNumber: number }[] };

type PreviewProperty = { name: string; type: string; value?: string; subtype?: string };

/**
 * The browser's summary of an object's first properties; `overflow` says it has more.
 */
type ObjectPreview = { overflow: boolean; properties: PreviewProperty[] };

export type PreviewedValue = RemoteValue & { preview?: ObjectPreview };

type ConsoleCalled = { type: string; args: PreviewedValue[]; timestamp: number; stackTrace?: StackTrace };

type ExceptionThrown = {
  timestamp: number;
  exceptionDetails: {
    text: string;
    exception?: RemoteValue;
    url?: string;
    scriptId?: string;
    lineNumber: number;
    columnNumber: number;
    stackTrace?: StackTrace;
  };
};

type LogEntryAdded = { entry: { level: string; text: string; timestamp: number; url?: string; lineNumber?: number } };

export type ConsoleEvent =
  | { method: 'Runtime.consoleAPICalled'; params: ConsoleCalled }
  | { method: 'Runtime.exceptionThrown'; params: ExceptionThrown }
  | { method: 'Log.entryAdded'; params: LogEntryAdded };

const CONSOLE_LEVELS: Readonly<Record<string, LogLevel>> = {
  error: 'error',
  assert: 'error',
  warning: 'warning',
  info: 'info',
  debug: 'debug',
  verbose: 'debug',
};

const levelOf = (type: string): LogLevel => CONSOLE_LEVELS[type] ?? 'log';

const PREVIEWED_SUBTYPES: readonly (string | undefined)[] = [undefined, 'array'];

const propertyText = (property: PreviewProperty): string =>
  property.type === 'string' ? JSON.stringify(property.value ?? '') : (property.value ?? property.type);

/**
 * Plain objects and arrays show their first properties, as the browser's console does; anything else its
 * description, strings quoted.
 */
export function valueText(value: PreviewedValue): string {
  const { preview, description = '' } = value;
  if (preview === undefined || value.type !== 'object' || !PREVIEWED_SUBTYPES.includes(value.subtype)) {
    return describeValue(value);
  }
  const isArray = value.subtype === 'array';
  const items = preview.properties.map((property) =>
    isArray ? propertyText(property) : `${property.name}: ${propertyText(property)}`,
  );
  const body = [...items, ...(preview.overflow ? ['…'] : [])].join(', ');

  if (isArray) return `${description} [${body}]`;
  return description === 'Object' ? `{${body}}` : `${description} {${body}}`;
}

/**
 * Strings print bare, as the browser's console shows them.
 */
const argumentText = (value: PreviewedValue): string =>
  value.type === 'string' ? String(value.value) : valueText(value);

const numberOf = (value: PreviewedValue): number => Number(value.value ?? value.description);

const SUBSTITUTIONS: Readonly<Record<string, (value: PreviewedValue) => string>> = {
  s: argumentText,
  d: (value) => String(Math.trunc(numberOf(value))),
  i: (value) => String(Math.trunc(numberOf(value))),
  f: (value) => String(numberOf(value)),
  o: valueText,
  O: valueText,
  c: () => '',
};

/**
 * A first string argument is a format, as in the browser's console: `%s`, `%d`, `%o`… take the next arguments in
 * turn and `%c` drops its style. Arguments left over follow it.
 */
export function formattedText(args: readonly PreviewedValue[]): string {
  const [first, ...rest] = args;
  if (first?.type !== 'string') return args.map(argumentText).join(' ');

  const remaining = [...rest];
  const text = String(first.value).replace(/%[sdifoOc]/g, (token) => {
    const value = remaining.shift();
    return value === undefined ? token : (SUBSTITUTIONS[token.slice(1)]?.(value) ?? token);
  });

  return [text, ...remaining.map(argumentText)].join(' ');
}

function topPlace(stackTrace: StackTrace | undefined): LogPlace | undefined {
  const top = stackTrace?.callFrames[0];

  return top === undefined
    ? undefined
    : { scriptId: top.scriptId, url: top.url, line: top.lineNumber, column: top.columnNumber };
}

export function entryOf(event: ConsoleEvent, id: number): LogEntry {
  if (event.method === 'Runtime.consoleAPICalled') {
    const { type, args, timestamp, stackTrace } = event.params;
    return { id, level: levelOf(type), text: formattedText(args), place: topPlace(stackTrace), timestamp };
  }
  if (event.method === 'Runtime.exceptionThrown') {
    const { exceptionDetails: details, timestamp } = event.params;
    const place = topPlace(details.stackTrace) ?? {
      scriptId: details.scriptId,
      url: details.url ?? '',
      line: details.lineNumber,
      column: details.columnNumber,
    };
    return { id, level: 'error', text: details.exception?.description ?? details.text, place, timestamp };
  }
  const { level, text, timestamp, url, lineNumber } = event.params.entry;
  const place = url === undefined ? undefined : { scriptId: undefined, url, line: lineNumber ?? 0, column: 0 };
  return { id, level: levelOf(level), text, place, timestamp };
}

export const withEntries = (current: readonly LogEntry[], added: readonly LogEntry[]): LogEntry[] =>
  [...current, ...added].slice(-MAX_LOG_ENTRIES);

export function shownEntries(entries: readonly LogEntry[], filter: string, levels: ReadonlySet<LogLevel>): LogEntry[] {
  const needle = filter.trim().toLowerCase();

  return entries.filter((entry) => levels.has(entry.level) && entry.text.toLowerCase().includes(needle));
}

export type LogLevel = (typeof LOG_LEVELS)[number];
