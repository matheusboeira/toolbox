import { useRef, useState } from 'react';
import {
  CONSOLE_METHODS,
  type ConsoleEvent,
  entryOf,
  type LogEntry,
  type LogLevel,
  withEntries,
} from './console-entries.ts';

const MAX_HISTORY = 100;

const CONSOLE_FLUSH_MILLISECONDS = 150;

const isConsoleMethod = (method: string): method is (typeof CONSOLE_METHODS)[number] =>
  CONSOLE_METHODS.some((known) => known === method);

/**
 * The page's console and the browser's own messages; a page that logs in a loop is applied in batches.
 */
export function useConsole() {
  const [entries, setEntries] = useState<readonly LogEntry[]>([]);
  const pending = useRef<LogEntry[]>([]);
  const nextId = useRef(0);
  const flushTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [history, setHistory] = useState<readonly string[]>([]);

  function push(entry: Omit<LogEntry, 'id'>) {
    pending.current.push({ ...entry, id: nextId.current });
    nextId.current += 1;
    flushTimer.current ??= setTimeout(flush, CONSOLE_FLUSH_MILLISECONDS);
  }

  function flush() {
    const batch = pending.current;

    flushTimer.current = undefined;
    pending.current = [];
    setEntries((current) => withEntries(current, batch));
  }

  /**
   * Tells whether the event was a console one.
   */
  function receive(method: string, params: unknown): boolean {
    if (!isConsoleMethod(method)) return false;

    push(entryOf({ method, params } as ConsoleEvent, 0));
    return true;
  }

  function clear() {
    clearTimeout(flushTimer.current);
    flushTimer.current = undefined;
    pending.current = [];
    setEntries([]);
  }

  /**
   * A line the panel writes itself: a command the user ran, and its answer.
   */
  function note(level: LogLevel, text: string) {
    push({ level, text, place: undefined, timestamp: Date.now() });
    if (level === 'command')
      setHistory((current) => [...current.filter((line) => line !== text), text].slice(-MAX_HISTORY));
  }

  return { entries, history, receive, note, clear };
}

export type ConsoleState = ReturnType<typeof useConsole>;
