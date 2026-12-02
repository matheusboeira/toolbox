import { cn } from 'cn';
import { Pencil, Undo2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuTrigger } from '@/components/ui/context-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { LineEditor } from './LineEditor.tsx';
import type { LineEdit } from './line-edit.ts';
import { type Breakpoint, breakpointKey, type Source } from './scripts.ts';
import { useValueHover, type ValueSource } from './useValueHover.ts';
import { ValueHover } from './ValueHover.tsx';

export type SourceViewProps = {
  source: Source | undefined;
  pausedLine: number | undefined;
  revealLine: number | undefined;
  highlight: string;
  breakpoints: readonly Breakpoint[];
  onToggleBreakpoint: (sourceUrl: string, line: number) => void;
  valueSource: ValueSource | undefined;
  lineEditing: LineEditing;
};

/**
 * Edits change the code the browser runs, in memory only.
 */
export type LineEditing = {
  lineEdits: ReadonlyMap<string, LineEdit>;
  editLine: (sourceUrl: string, line: number, text: string) => Promise<void>;
};

/**
 * The gutter's `w-16` plus the row's `pr-4`, beside the widest line.
 */
const LINE_GUTTER = '5rem';

export function SourceView({ source, ...lines }: SourceViewProps) {
  const { t } = useTranslation();

  return (
    <section
      aria-label={t('debugger.code')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
      <header className="flex min-w-0 items-center border-b px-4 py-2.5">
        {source !== undefined && (
          <span className="truncate font-medium text-sm" title={source.url}>
            {source.url}
          </span>
        )}
      </header>
      {source === undefined ? (
        <p className="grid flex-1 place-items-center p-10 text-muted-foreground text-sm">{t('debugger.pickSource')}</p>
      ) : (
        <CodeLines key={source.url} source={source} {...lines} />
      )}
    </section>
  );
}

type CodeLinesProps = Omit<SourceViewProps, 'source'> & { source: Source };

function CodeLines({
  source,
  pausedLine,
  revealLine,
  highlight,
  breakpoints,
  onToggleBreakpoint,
  valueSource,
  lineEditing,
}: CodeLinesProps) {
  const { t } = useTranslation();
  const [menuLine, setMenuLine] = useState<number>();
  const [editingLine, setEditingLine] = useState<number>();
  const hover = useValueHover(valueSource);
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const syntaxLines = useSyntaxColors(source.url.replace(/[?#].*$/, ''), source.lines);
  const highlights = rangesByLine(findInLines(source.lines, highlight.trim()));
  const breakpointLines = new Set(
    breakpoints.filter((breakpoint) => breakpoint.sourceUrl === source.url).map((breakpoint) => breakpoint.line),
  );
  const editOf = (line: number | undefined) =>
    line === undefined ? undefined : lineEditing.lineEdits.get(breakpointKey({ sourceUrl: source.url, line }));
  const menuEdit = editOf(menuLine);
  useEffect(() => {
    if (revealLine !== undefined) listRef.current?.scrollToIndex(revealLine, { align: 'center' });
  }, [revealLine]);

  function submitEdit(line: number, text: string) {
    const isRestoring = text === editOf(line)?.originalText;

    lineEditing
      .editLine(source.url, line, text)
      .then(() => {
        setEditingLine(undefined);
        toast.success(t(isRestoring ? 'debugger.lineEdit.restored' : 'debugger.lineEdit.edited'));
      })
      .catch((error: unknown) =>
        toast.error(t('debugger.lineEdit.failed'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger
        asChild
        onContextMenu={(event) => {
          hover.close();
          setMenuLine(lineAt(event.target));
        }}
      >
        <div
          ref={scrollRef}
          onScroll={hover.close}
          className="min-h-0 flex-1 overflow-auto py-2 font-mono text-xs leading-relaxed"
        >
          <div style={{ width: `calc(${widestLine(source.lines)}ch + ${LINE_GUTTER})`, minWidth: '100%' }}>
            <Virtualizer ref={listRef} scrollRef={scrollRef}>
              {source.lines.map((text, line) => {
                const number = line + 1;
                const hasBreakpoint = breakpointLines.has(line);
                const label = t(hasBreakpoint ? 'debugger.breakpoints.remove' : 'debugger.breakpoints.add', {
                  line: number,
                });

                return (
                  <div
                    key={number}
                    data-line={line}
                    className={cn(
                      'flex pr-4',
                      editOf(line) !== undefined && 'bg-match/20',
                      line === revealLine && 'bg-accent',
                      line === pausedLine && 'bg-primary/15 shadow-[inset_2px_0_0_var(--primary)]',
                    )}
                  >
                    <button
                      type="button"
                      aria-label={label}
                      title={label}
                      onClick={() => onToggleBreakpoint(source.url, line)}
                      className="group flex w-16 shrink-0 items-center justify-end gap-1.5 pr-3 text-muted-foreground tabular-nums"
                    >
                      <span
                        aria-hidden
                        className={cn(
                          'size-2 rounded-full',
                          hasBreakpoint ? 'bg-destructive' : 'bg-destructive/40 opacity-0 group-hover:opacity-100',
                        )}
                      />
                      {number}
                    </button>
                    {line === editingLine ? (
                      <LineEditor
                        initialText={text}
                        label={t('debugger.lineEdit.label', { line: number })}
                        onSubmit={(edited) => submitEdit(line, edited)}
                        onCancel={() => setEditingLine(undefined)}
                      />
                    ) : (
                      <span
                        className="whitespace-pre"
                        style={{ tabSize: TAB_SIZE }}
                        onPointerMove={(event) => hover.hoverText(event, text)}
                        onPointerLeave={hover.leave}
                      >
                        <HighlightedText text={text} ranges={highlights.get(line) ?? []} tokens={syntaxLines?.[line]} />
                      </span>
                    )}
                  </div>
                );
              })}
            </Virtualizer>
          </div>
          <ValueHover
            shown={hover.shown}
            actions={valueSource?.actions}
            onKeep={hover.keep}
            onLeave={hover.leave}
            onClose={hover.close}
          />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem disabled={menuLine === undefined} onSelect={() => setEditingLine(menuLine)}>
          <Pencil aria-hidden />
          {t('debugger.lineEdit.edit')}
        </ContextMenuItem>
        <ContextMenuItem
          disabled={menuEdit === undefined || menuLine === undefined}
          onSelect={() => menuEdit && menuLine !== undefined && submitEdit(menuLine, menuEdit.originalText)}
        >
          <Undo2 aria-hidden />
          {t('debugger.lineEdit.restore')}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

function lineAt(target: EventTarget): number | undefined {
  const row = target instanceof Element ? target.closest<HTMLElement>('[data-line]') : null;
  const line = Number(row?.dataset.line);

  return Number.isInteger(line) ? line : undefined;
}
