import { cn } from 'cn';
import { Pencil, Undo2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuTrigger } from '@/components/ui/context-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { FindBar } from '../search/FindBar.tsx';
import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useFileFind } from '../search/useFileFind.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { LineEditor } from './LineEditor.tsx';
import type { LineEdit } from './line-edit.ts';
import { SourceActions } from './SourceActions.tsx';
import { type Breakpoint, breakpointKey, isBreakpointOn, pathOf, type Source } from './scripts.ts';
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
  markSaved: (sourceUrl: string) => void;
  restoreFile: (sourceUrl: string) => Promise<void>;
  origin: string | undefined;
};

/**
 * The gutter's `w-16` plus the row's `pr-4`, beside the widest line.
 */
const LINE_GUTTER = '5rem';

const BREAKPOINT_DOTS = {
  on: 'bg-destructive',
  off: 'border border-destructive',
  none: 'bg-destructive/40 opacity-0 group-hover:opacity-100',
} as const;

export function SourceView({ source, ...lines }: SourceViewProps) {
  const { t } = useTranslation();
  const [isEditing, setIsEditing] = useState(false);

  return (
    <section
      aria-label={t('debugger.code')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
      <header className="flex min-h-11 min-w-0 items-center gap-2 border-b py-1.5 pr-2 pl-4">
        {source !== undefined && (
          <>
            <SourcePath url={source.url} />
            <SourceActions
              source={source}
              lineEditing={lines.lineEditing}
              isEditing={isEditing}
              onToggleEditing={() => setIsEditing(!isEditing)}
            />
          </>
        )}
      </header>
      {source === undefined ? (
        <p className="grid flex-1 place-items-center p-10 text-muted-foreground text-sm">{t('debugger.pickSource')}</p>
      ) : (
        <CodeLines key={source.url} source={source} isEditing={isEditing} {...lines} />
      )}
    </section>
  );
}

type CodeLinesProps = Omit<SourceViewProps, 'source'> & { source: Source; isEditing: boolean };

function CodeLines({
  source,
  pausedLine,
  revealLine,
  highlight,
  breakpoints,
  onToggleBreakpoint,
  valueSource,
  lineEditing,
  isEditing,
}: CodeLinesProps) {
  const { t } = useTranslation();
  const [menuLine, setMenuLine] = useState<number>();
  const [editingLine, setEditingLine] = useState<number>();
  const hover = useValueHover(valueSource);
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const syntaxPath = source.url.replace(/[?#].*$/, '');
  const syntaxLines = useSyntaxColors(syntaxPath, source.lines);
  const find = useFileFind(source.lines, [], undefined);
  const isFinding = find.isOpen && find.query !== '';
  const searchRanges = rangesByLine(findInLines(source.lines, highlight.trim()));
  const rangesOf = (line: number) => (isFinding ? find.highlights.get(line + 1) : searchRanges.get(line)) ?? [];
  const shownLine = isFinding && find.activeLine !== undefined ? find.activeLine - 1 : revealLine;
  const breakpointLines = new Map(
    breakpoints
      .filter((breakpoint) => breakpoint.sourceUrl === source.url)
      .map((breakpoint) => [breakpoint.line, isBreakpointOn(breakpoint) ? 'on' : 'off'] as const),
  );
  const editOf = (line: number | undefined) => {
    const lineEdit =
      line === undefined ? undefined : lineEditing.lineEdits.get(breakpointKey({ sourceUrl: source.url, line }));

    return lineEdit !== undefined && source.lines[lineEdit.line] !== lineEdit.savedText ? lineEdit : undefined;
  };
  const menuEdit = editOf(menuLine);
  useEffect(() => {
    if (shownLine !== undefined) listRef.current?.scrollToIndex(shownLine, { align: 'center' });
  }, [shownLine]);

  function submitEdit(line: number, text: string) {
    const isRestoring = text === editOf(line)?.savedText;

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
    <>
      <ContextMenu>
        <ContextMenuTrigger
          asChild
          onContextMenu={(event) => {
            hover.close();
            setMenuLine(lineAt(event.target));
          }}
          onDoubleClick={(event) => {
            if (isEditing && !isOnButton(event.target)) setEditingLine(lineAt(event.target));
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
                        line === shownLine && 'bg-accent',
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
                          className={cn('size-2 rounded-full', BREAKPOINT_DOTS[breakpointLines.get(line) ?? 'none'])}
                        />
                        {number}
                      </button>
                      {line === editingLine ? (
                        <LineEditor
                          path={syntaxPath}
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
                          <HighlightedText text={text} ranges={rangesOf(line)} tokens={syntaxLines?.[line]} />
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
          <ContextMenuItem disabled={!isEditing || menuLine === undefined} onSelect={() => setEditingLine(menuLine)}>
            <Pencil aria-hidden />
            {t('debugger.lineEdit.edit')}
          </ContextMenuItem>
          <ContextMenuItem
            disabled={menuEdit === undefined || menuLine === undefined}
            onSelect={() => menuEdit && menuLine !== undefined && submitEdit(menuLine, menuEdit.savedText)}
          >
            <Undo2 aria-hidden />
            {t('debugger.lineEdit.restore')}
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>
      {find.isOpen && (
        <FindBar
          focusKey={find.openings}
          query={find.query}
          total={find.matches.length}
          current={find.current}
          onQueryChange={find.changeQuery}
          onNext={find.next}
          onPrevious={find.previous}
          onClose={find.close}
        />
      )}
    </>
  );
}

/**
 * Folders give way before the file name when the header is narrow; the full URL stays in the title.
 */
function SourcePath({ url }: { url: string }) {
  const path = pathOf(url).replace(/^\//, '');
  const cut = path.lastIndexOf('/') + 1;

  return (
    <span className="flex min-w-0 font-medium text-sm" title={url}>
      <span className="truncate text-muted-foreground">{path.slice(0, cut)}</span>
      <span className="shrink-0">{path.slice(cut)}</span>
    </span>
  );
}

const isOnButton = (target: EventTarget): boolean => target instanceof Element && target.closest('button') !== null;

function lineAt(target: EventTarget): number | undefined {
  const row = target instanceof Element ? target.closest<HTMLElement>('[data-line]') : null;
  const line = Number(row?.dataset.line);

  return Number.isInteger(line) ? line : undefined;
}
