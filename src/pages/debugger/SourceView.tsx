import { cn } from 'cn';
import { Pencil, Undo2 } from 'lucide-react';
import { type ReactNode, useEffect, useEffectEvent, useRef, useState } from 'react';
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
import { type Word, wordAt, wordSpan } from './definitions.ts';
import { LineEditor } from './LineEditor.tsx';
import type { LineEdit } from './line-edit.ts';
import { toastWithReload } from './reload-toast.ts';
import { SourceActions } from './SourceActions.tsx';
import { type Breakpoint, breakpointKey, isBreakpointOn, pathOf, type Source } from './scripts.ts';
import { columnAt, useValueHover, type ValueSource } from './useValueHover.ts';
import { ValueHover } from './ValueHover.tsx';

export type SourceViewProps = {
  source: Source | undefined;
  tabBar: ReactNode;
  pausedLine: number | undefined;
  revealLine: number | undefined;
  highlight: string;
  breakpoints: readonly Breakpoint[];
  onToggleBreakpoint: (sourceUrl: string, line: number) => void;
  valueSource: ValueSource | undefined;
  /**
   * Ctrl+click on a name; `line` is the clicked line.
   */
  onGoToDefinition: (url: string, line: number, word: Word) => void;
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
  reloadPage: () => Promise<void>;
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

export function SourceView({ source, tabBar, ...lines }: SourceViewProps) {
  const { t } = useTranslation();
  const [isEditing, setIsEditing] = useState(false);

  return (
    <section
      aria-label={t('debugger.code')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
      {tabBar}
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

type CodeLinesProps = Omit<SourceViewProps, 'source' | 'tabBar'> & { source: Source; isEditing: boolean };

function CodeLines({
  source,
  pausedLine,
  revealLine,
  highlight,
  breakpoints,
  onToggleBreakpoint,
  valueSource,
  onGoToDefinition,
  lineEditing,
  isEditing,
}: CodeLinesProps) {
  const { t } = useTranslation();
  const [menuLine, setMenuLine] = useState<number>();
  const [editingLine, setEditingLine] = useState<number>();
  const [selectedLine, setSelectedLine] = useState(revealLine);
  const [seenRevealLine, setSeenRevealLine] = useState(revealLine);
  const hover = useValueHover(valueSource);
  const isLinking = useIsCtrlHeld();
  const linkUnderline = useLinkUnderline(isLinking, source.lines);
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const syntaxPath = source.url.replace(/[?#].*$/, '');
  const syntaxLines = useSyntaxColors(syntaxPath, source.lines);
  const find = useFileFind(source.lines, [], undefined);
  const isFinding = find.isOpen && find.query !== '';
  const searchRanges = rangesByLine(findInLines(source.lines, highlight.trim()));
  const rangesOf = (line: number) => (isFinding ? find.highlights.get(line + 1) : searchRanges.get(line)) ?? [];
  const foundLine = isFinding && find.activeLine !== undefined ? find.activeLine - 1 : undefined;
  const shownLine = foundLine ?? revealLine;
  const markedLine = foundLine ?? selectedLine;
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
  if (revealLine !== seenRevealLine) {
    setSeenRevealLine(revealLine);
    setSelectedLine(revealLine);
  }
  useEffect(() => {
    if (shownLine !== undefined) listRef.current?.scrollToIndex(shownLine, { align: 'center' });
  }, [shownLine]);

  function submitEdit(line: number, text: string) {
    const isRestoring = text === editOf(line)?.savedText;

    lineEditing
      .editLine(source.url, line, text)
      .then(() => {
        setEditingLine(undefined);
        toastWithReload(
          t(isRestoring ? 'debugger.lineEdit.restored' : 'debugger.lineEdit.edited'),
          lineEditing.reloadPage,
        );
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
          className="select-text"
          onContextMenu={(event) => {
            hover.close();
            setMenuLine(lineAt(event.target));
          }}
          onDoubleClick={(event) => {
            if (isEditing && !isOnButton(event.target)) setEditingLine(lineAt(event.target));
          }}
          onClick={(event) => {
            const clicked = event.ctrlKey || event.metaKey ? pointedWord(event.nativeEvent, source.lines) : undefined;
            if (clicked !== undefined) onGoToDefinition(source.url, clicked.line, clicked.word);
            else setSelectedLine(lineAt(event.target) ?? selectedLine);
          }}
          onMouseMove={linkUnderline.onMouseMove}
          onMouseLeave={linkUnderline.onMouseLeave}
        >
          <div
            ref={scrollRef}
            onScroll={hover.close}
            className={cn(
              'min-h-0 flex-1 overflow-auto py-2 font-mono text-xs leading-relaxed',
              isLinking && '[&_[data-code]]:cursor-pointer',
            )}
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
                        line === markedLine && 'bg-accent',
                        line === pausedLine && 'bg-primary/15 shadow-[inset_2px_0_0_var(--primary)]',
                      )}
                    >
                      <button
                        type="button"
                        aria-label={label}
                        title={label}
                        onClick={() => onToggleBreakpoint(source.url, line)}
                        className="group relative flex w-16 shrink-0 select-none items-center justify-end gap-1.5 pr-3 text-muted-foreground tabular-nums"
                      >
                        {editOf(line) !== undefined && (
                          <span aria-hidden className="absolute inset-y-0 right-1 w-[3px] bg-match" />
                        )}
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
                          data-code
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

type Pointer = { target: EventTarget | null; clientX: number; clientY: number };

type PointedWord = { line: number; word: Word; code: HTMLElement; start: number; end: number };

function pointedWord(pointer: Pointer, lines: readonly string[]): PointedWord | undefined {
  const code = pointer.target instanceof Element ? pointer.target.closest<HTMLElement>('[data-code]') : null;
  const line = lineAt(pointer.target);
  const column = code === null ? undefined : columnAt(code, pointer.clientX, pointer.clientY);
  const text = line === undefined ? '' : (lines[line] ?? '');
  const span = column === undefined ? undefined : wordSpan(text, column);
  const word = column === undefined ? undefined : wordAt(text, column);

  return line === undefined || code === null || span === undefined || word === undefined
    ? undefined
    : { line, word, code, ...span };
}

const LINK_HIGHLIGHT = 'definition-link';

/**
 * Underlines through the CSS Custom Highlight API, so the colored token spans stay as they are.
 */
function useLinkUnderline(isLinking: boolean, lines: readonly string[]) {
  const pointerRef = useRef<{ clientX: number; clientY: number }>(undefined);

  const underline = useEffectEvent((isOn: boolean) => {
    const pointer = pointerRef.current;
    const target = pointer === undefined ? null : document.elementFromPoint(pointer.clientX, pointer.clientY);
    const pointed = isOn && pointer !== undefined ? pointedWord({ target, ...pointer }, lines) : undefined;

    if (pointed === undefined) CSS.highlights.delete(LINK_HIGHLIGHT);
    else CSS.highlights.set(LINK_HIGHLIGHT, new Highlight(textRange(pointed.code, pointed.start, pointed.end)));
  });

  useEffect(() => {
    underline(isLinking);
    return () => {
      CSS.highlights.delete(LINK_HIGHLIGHT);
    };
  }, [isLinking]);

  return {
    onMouseMove: (event: { clientX: number; clientY: number }) => {
      pointerRef.current = { clientX: event.clientX, clientY: event.clientY };
      if (isLinking) underline(true);
    },
    onMouseLeave: () => {
      pointerRef.current = undefined;
      CSS.highlights.delete(LINK_HIGHLIGHT);
    },
  };
}

/**
 * Offsets count the element's whole text, across its token spans.
 */
function textRange(element: HTMLElement, start: number, end: number): Range {
  const range = document.createRange();
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let offset = 0;

  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const length = node.textContent?.length ?? 0;
    if (start >= offset && start < offset + length) range.setStart(node, start - offset);
    if (end > offset && end <= offset + length) range.setEnd(node, end - offset);
    offset += length;
  }
  return range;
}

/**
 * Held Ctrl turns names into links, as in an editor; the pointer shows it.
 */
function useIsCtrlHeld(): boolean {
  const [isHeld, setIsHeld] = useState(false);

  useEffect(() => {
    const update = (event: KeyboardEvent) => setIsHeld(event.ctrlKey || event.metaKey);
    const release = () => setIsHeld(false);

    window.addEventListener('keydown', update);
    window.addEventListener('keyup', update);
    window.addEventListener('blur', release);

    return () => {
      window.removeEventListener('keydown', update);
      window.removeEventListener('keyup', update);
      window.removeEventListener('blur', release);
    };
  }, []);

  return isHeld;
}

function lineAt(target: EventTarget | null): number | undefined {
  const row = target instanceof Element ? target.closest<HTMLElement>('[data-line]') : null;
  const line = Number(row?.dataset.line);

  return Number.isInteger(line) ? line : undefined;
}
