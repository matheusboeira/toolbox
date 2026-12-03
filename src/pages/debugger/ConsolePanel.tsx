import { cn } from 'cn';
import { Ban, ChevronLeft, ChevronRight, CircleX, Info, TriangleAlert } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { VList, type VListHandle } from 'virtua';
import { Button } from '@/components/ui/button.tsx';
import { DropdownMenuCheckboxItem } from '@/components/ui/dropdown-menu.tsx';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type LogEntry, type LogLevel, type LogPlace, shownEntries } from './console-entries.ts';
import { FilterMenu } from './FilterMenu.tsx';
import { requestName } from './network-requests.ts';
import { PANEL_FIELD } from './panel-classes.ts';
import type { DebuggerState } from './useDebugger.ts';

const END_SLACK_PIXELS = 24;

const LEVEL_GROUPS = {
  errors: ['error'],
  warnings: ['warning'],
  others: ['info', 'log', 'debug'],
} as const satisfies Record<string, readonly LogLevel[]>;

const LEVEL_STYLES: Readonly<Record<LogLevel, string>> = {
  error: 'bg-destructive/10 text-destructive',
  warning: 'bg-warning/10',
  info: '',
  log: '',
  debug: 'text-muted-foreground',
  command: 'text-primary-ink',
  result: '',
};

const ALWAYS_SHOWN: readonly LogLevel[] = ['command', 'result'];

const HISTORY_STEPS: Readonly<Record<string, number>> = { ArrowUp: -1, ArrowDown: 1 };

const LEVEL_ICONS = {
  error: <CircleX aria-hidden className="size-3.5 text-destructive" />,
  warning: <TriangleAlert aria-hidden className="size-3.5 text-warning" />,
  info: <Info aria-hidden className="size-3.5 text-muted-foreground" />,
  command: <ChevronRight aria-hidden className="size-3.5 text-primary-ink" />,
  result: <ChevronLeft aria-hidden className="size-3.5 text-muted-foreground" />,
} as const;

type Logs = DebuggerState['logs'];

export type ConsolePanelProps = { logs: Logs; onOpen: (sourceUrl: string, line: number) => void };

export function ConsolePanel({ logs, onOpen }: ConsolePanelProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const [groups, setGroups] = useState<ReadonlySet<LevelGroup>>(new Set(LEVEL_GROUP_NAMES));
  const levels = new Set<LogLevel>([...ALWAYS_SHOWN, ...[...groups].flatMap((group) => LEVEL_GROUPS[group])]);
  const shown = shownEntries(logs.entries, filter, levels);

  function toggle(group: LevelGroup) {
    const next = new Set(groups);
    if (next.has(group)) next.delete(group);
    else next.add(group);
    setGroups(next);
  }

  return (
    <>
      <div className="flex items-center gap-2">
        <Input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder={t('debugger.console.filter')}
          aria-label={t('debugger.console.filter')}
          spellCheck={false}
          className={PANEL_FIELD}
        />
        <FilterMenu
          label={t('debugger.console.levels')}
          isNarrowed={groups.size < LEVEL_GROUP_NAMES.length}
          count={groups.size}
        >
          {LEVEL_GROUP_NAMES.map((group) => (
            <DropdownMenuCheckboxItem
              key={group}
              checked={groups.has(group)}
              onCheckedChange={() => toggle(group)}
              onSelect={(event) => event.preventDefault()}
            >
              {t(`debugger.console.${group}`)}
            </DropdownMenuCheckboxItem>
          ))}
        </FilterMenu>
        <span className="shrink-0 text-muted-foreground tabular-nums">
          {t('debugger.console.summary', { shown: shown.length, total: logs.entries.length })}
        </span>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('debugger.console.clear')}
          title={t('debugger.console.clear')}
          onClick={logs.clear}
          className="shrink-0"
        >
          <Ban aria-hidden />
        </Button>
      </div>
      <EntryList logs={logs} entries={shown} hasAny={logs.entries.length > 0} onOpen={onOpen} />
      <CommandLine logs={logs} />
    </>
  );
}

type EntryListProps = ConsolePanelProps & { entries: readonly LogEntry[]; hasAny: boolean };

/**
 * Follows new messages at the end until the user scrolls up to read.
 */
function EntryList({ logs, entries, hasAny, onOpen }: EntryListProps) {
  const { t } = useTranslation();
  const listRef = useRef<VListHandle>(null);
  const isAtEnd = useRef(true);

  useEffect(() => {
    if (isAtEnd.current && entries.length > 0) listRef.current?.scrollToIndex(entries.length - 1, { align: 'end' });
  }, [entries.length]);

  if (entries.length === 0) {
    return (
      <p className="flex-1 p-2 text-muted-foreground">
        {t(hasAny ? 'debugger.console.noMatch' : 'debugger.console.empty')}
      </p>
    );
  }

  function followEnd(offset: number) {
    const list = listRef.current;
    if (list !== null) isAtEnd.current = offset + list.viewportSize >= list.scrollSize - END_SLACK_PIXELS;
  }

  return (
    <VList ref={listRef} className="min-h-0 flex-1" onScroll={followEnd}>
      {entries.map((entry) => (
        <div
          key={entry.id}
          className={cn('flex items-start gap-1.5 border-b px-2 py-1 font-mono text-xs', LEVEL_STYLES[entry.level])}
        >
          <span className="flex h-4 w-3.5 shrink-0 items-center">
            {entry.level in LEVEL_ICONS && LEVEL_ICONS[entry.level as keyof typeof LEVEL_ICONS]}
          </span>
          <span className="min-w-0 flex-1 select-text whitespace-pre-wrap break-words">{entry.text}</span>
          <EntryPlace place={entry.place} logs={logs} onOpen={onOpen} />
        </div>
      ))}
    </VList>
  );
}

/**
 * Enter runs the line; the arrows walk back through what was run before.
 */
function CommandLine({ logs }: { logs: Logs }) {
  const { t } = useTranslation();
  const [text, setText] = useState('');
  const [position, setPosition] = useState<number>();

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    const step = HISTORY_STEPS[event.key];

    if (event.key === 'Enter' && text.trim() !== '') {
      logs.run(text);
      setText('');
      setPosition(undefined);
    }
    if (step === undefined) return;

    event.preventDefault();
    const moved = Math.min(logs.history.length, Math.max(0, (position ?? logs.history.length) + step));
    setPosition(moved);
    setText(logs.history[moved] ?? '');
  }

  return (
    <div className="flex items-center gap-1.5 rounded-md border px-2 focus-within:ring-1 focus-within:ring-ring">
      <ChevronRight aria-hidden className="size-3.5 shrink-0 text-primary-ink" />
      <input
        value={text}
        disabled={!logs.canRun}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={handleKey}
        placeholder={t(logs.isPaused ? 'debugger.console.runPaused' : 'debugger.console.run')}
        aria-label={t('debugger.console.runLabel')}
        spellCheck={false}
        className="h-7 min-w-0 flex-1 bg-transparent font-mono text-xs outline-none placeholder:font-sans placeholder:text-muted-foreground disabled:cursor-not-allowed"
      />
    </div>
  );
}

function EntryPlace({ place, logs, onOpen }: { place: LogPlace | undefined } & ConsolePanelProps) {
  const { t } = useTranslation();
  const source = logs.sourceOf(place);
  if (place === undefined || place.url === '') return null;
  if (source === undefined) {
    return (
      <span className="max-w-32 shrink-0 truncate text-muted-foreground" title={place.url}>
        {requestName(place.url)}
      </span>
    );
  }

  const label = `${requestName(source.sourceUrl)}:${source.line + 1}`;
  return (
    <button
      type="button"
      title={t('debugger.console.openSource', { file: source.sourceUrl, line: source.line + 1 })}
      onClick={() => onOpen(source.sourceUrl, source.line)}
      className="max-w-32 shrink-0 truncate text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
    >
      {label}
    </button>
  );
}

const LEVEL_GROUP_NAMES = Object.keys(LEVEL_GROUPS) as LevelGroup[];

type LevelGroup = keyof typeof LEVEL_GROUPS;
