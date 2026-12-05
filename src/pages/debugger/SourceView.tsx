import { cn } from 'cn';
import { Filter, type LucideIcon, MessageSquareText, Undo2 } from 'lucide-react';
import { type ReactNode, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { FindBar } from '../search/FindBar.tsx';
import { useFileFind } from '../search/useFileFind.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { type Word, wordAt, wordSpan } from './definitions.ts';
import { FileEditor, type ScrollSpot } from './FileEditor.tsx';
import { isLineChanged, type LineEdit, type LineRange } from './line-edit.ts';
import { scrollLineIntoView } from './reveal-line.ts';
import { SourceActions } from './SourceActions.tsx';
import {
  BREAKPOINT_RULES,
  type Breakpoint,
  type BreakpointRule,
  isBreakpointOn,
  isReadOnlySource,
  pathOf,
  ruleOf,
  type Source,
} from './scripts.ts';
import { rangesByLine } from './search-sources.ts';
import { type FileEditing, useFileEditing } from './useFileEditing.ts';
import type { ProjectFolderState } from './useProjectFolder.ts';
import { columnAt, useValueHover, type ValueSource } from './useValueHover.ts';
import { ValueHover } from './ValueHover.tsx';

export type SourceViewProps = {
  source: Source | undefined;
  tabBar: ReactNode;
  placeholder: ReactNode;
  pausedLine: number | undefined;
  revealLine: number | undefined;
  /**
   * Changes on every visit, so revealing the line already shown scrolls to it again.
   */
  revealCount: number;
  highlight: RegExp | undefined;
  breakpoints: readonly Breakpoint[];
  areBreakpointsActive: boolean;
  onToggleBreakpoint: (sourceUrl: string, line: number) => void;
  onSwitchBreakpoint: (breakpoint: Breakpoint, isOn: boolean) => void;
  onEditBreakpointRule: (sourceUrl: string, line: number, rule: BreakpointRule) => void;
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
  editBlock: (sourceUrl: string, range: LineRange, text: string) => Promise<void>;
  editFile: (sourceUrl: string, text: string) => Promise<void>;
  markSaved: (sourceUrl: string) => void;
  restoreFile: (sourceUrl: string) => Promise<void>;
  reloadPage: () => Promise<void>;
  /**
   * Edits made since the page last loaded, which run only once it loads again.
   */
  isReloadPending: boolean;
  /**
   * Edits are kept between sessions; off, the page runs its own files and nothing can be edited.
   */
  isEditingOn: boolean;
  changeEditingOn: (isOn: boolean) => Promise<void>;
  projectFolder: ProjectFolderState;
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

const INACTIVE_BREAKPOINT_DOTS: Readonly<Record<keyof typeof BREAKPOINT_DOTS, string>> = {
  ...BREAKPOINT_DOTS,
  on: 'bg-destructive/40',
  off: 'border border-destructive/40',
};

export function SourceView({ source, tabBar, placeholder, ...lines }: SourceViewProps) {
  const { t } = useTranslation();

  return (
    <section
      aria-label={t('debugger.code')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
      {tabBar}
      {source === undefined ? placeholder : <OpenSource key={source.url} source={source} {...lines} />}
    </section>
  );
}

/**
 * The header's lock and the code share one editing state, which starts over with each file.
 */
function OpenSource({ source, ...lines }: Omit<CodeLinesProps, 'fileEditing'>) {
  const lineEditing = isReadOnlySource(source) ? { ...lines.lineEditing, isEditingOn: false } : lines.lineEditing;
  const fileEditing = useFileEditing(source, lineEditing);

  return (
    <>
      <header className="flex min-h-9 min-w-0 items-center gap-2 border-b py-1 pr-2 pl-4">
        <SourcePath url={source.url} />
        <SourceActions source={source} lineEditing={lineEditing} fileEditing={fileEditing} />
      </header>
      <CodeLines source={source} fileEditing={fileEditing} {...lines} lineEditing={lineEditing} />
    </>
  );
}

type CodeLinesProps = Omit<SourceViewProps, 'source' | 'tabBar' | 'placeholder'> & {
  source: Source;
  fileEditing: FileEditing;
};

function CodeLines({
  source,
  pausedLine,
  revealLine,
  revealCount,
  highlight,
  breakpoints,
  areBreakpointsActive,
  onToggleBreakpoint,
  onSwitchBreakpoint,
  onEditBreakpointRule,
  valueSource,
  onGoToDefinition,
  lineEditing,
  fileEditing,
}: CodeLinesProps) {
  const { t } = useTranslation();
  const { editing } = fileEditing;
  const [selectedLine, setSelectedLine] = useState(revealLine);
  const revealKey = `${revealCount}:${revealLine}`;
  const [seenRevealKey, setSeenRevealKey] = useState(revealKey);
  const [scrollTarget, setScrollTarget] = useState({ line: revealLine });
  const hover = useValueHover(valueSource);
  const isLinking = useIsCtrlHeld();
  const linkUnderline = useLinkUnderline(isLinking, source.lines);
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const editorScroll = useRef<ScrollSpot>(undefined);
  const syntaxPath = source.url.replace(/[?#].*$/, '');
  const syntaxLines = useSyntaxColors(syntaxPath, source.lines);
  const find = useFileFind(source.lines, [], undefined);
  const isFinding = find.isOpen && find.query !== '';
  const searchRanges = rangesByLine(source.lines, highlight);
  const rangesOf = (line: number) => (isFinding ? find.highlights.get(line + 1) : searchRanges.get(line)) ?? [];
  const foundLine = isFinding && find.activeLine !== undefined ? find.activeLine - 1 : undefined;
  const markedLine = foundLine ?? selectedLine;
  /**
   * Shift+click turns an existing breakpoint off or on instead of removing it, as in the browser's own tools.
   */
  function clickGutter(line: number, isShifted: boolean) {
    const breakpoint = breakpoints.find((known) => known.sourceUrl === source.url && known.line === line);

    if (isShifted && breakpoint !== undefined) onSwitchBreakpoint(breakpoint, !isBreakpointOn(breakpoint));
    else onToggleBreakpoint(source.url, line);
  }

  const dots = areBreakpointsActive ? BREAKPOINT_DOTS : INACTIVE_BREAKPOINT_DOTS;
  const ruleLines = new Set(
    breakpoints
      .filter((breakpoint) => breakpoint.sourceUrl === source.url && ruleOf(breakpoint) !== undefined)
      .map((breakpoint) => breakpoint.line),
  );
  const breakpointLines = new Map(
    breakpoints
      .filter((breakpoint) => breakpoint.sourceUrl === source.url)
      .map((breakpoint) => [breakpoint.line, isBreakpointOn(breakpoint) ? 'on' : 'off'] as const),
  );
  if (revealKey !== seenRevealKey) {
    setSeenRevealKey(revealKey);
    setSelectedLine(revealLine);
    setScrollTarget({ line: revealLine });
  }
  /**
   * The editor opens over the lines; when it closes, the lines take the spot it was scrolled to.
   */
  useLayoutEffect(() => {
    const scroller = scrollRef.current;
    const scroll = editorScroll.current;
    if (editing !== undefined || scroller === null || scroll === undefined) return;

    scroller.scrollTop = scroll.top;
    scroller.scrollLeft = scroll.left;
    editorScroll.current = undefined;
  }, [editing]);

  useEffect(() => {
    const line = foundLine ?? scrollTarget.line;

    const view = listRef.current;
    if (line !== undefined && view !== null) scrollLineIntoView(view, line);
  }, [foundLine, scrollTarget]);

  function codeOf(line: number, text: string) {
    return (
      <span
        data-code
        className="whitespace-pre"
        style={{ tabSize: TAB_SIZE }}
        onPointerMove={(event) => hover.hoverText(event, text)}
        onPointerLeave={hover.leave}
      >
        <HighlightedText
          text={text}
          ranges={rangesOf(line)}
          tokens={syntaxLines?.[line]}
          current={find.currentRangeOf(line + 1)}
        />
      </span>
    );
  }

  return (
    <>
      <div className="relative flex min-h-0 flex-1 flex-col">
        <ContextMenu>
          <ContextMenuTrigger
            asChild
            className="select-text"
            onContextMenu={(event) => {
              hover.close();
              fileEditing.openMenu(event.target);
            }}
            onMouseDown={(event) => {
              const isPlainPress = event.button === 0 && !event.ctrlKey && !event.metaKey;
              const pressed = lineAt(event.target);
              if (!isPlainPress || pressed === undefined) return;

              setSelectedLine(pressed);
              fileEditing.point(pressed);
            }}
            onClick={(event) => {
              const clicked = event.ctrlKey || event.metaKey ? pointedWord(event.nativeEvent, source.lines) : undefined;
              if (clicked !== undefined) onGoToDefinition(source.url, clicked.line, clicked.word);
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
                          line === markedLine && 'bg-selected',
                          line === pausedLine && 'bg-paused/20 shadow-[inset_2px_0_0_var(--paused)]',
                        )}
                      >
                        <button
                          type="button"
                          aria-label={label}
                          title={label}
                          onClick={(event) => clickGutter(line, event.shiftKey)}
                          className="group relative flex w-16 shrink-0 select-none items-center justify-end gap-1.5 pr-3 text-muted-foreground tabular-nums"
                        >
                          {isLineChanged(lineEditing.lineEdits.values(), source.url, line) && (
                            <span aria-hidden className="absolute inset-y-0 right-1 w-[3px] bg-edited" />
                          )}
                          <span
                            aria-hidden
                            className={cn(
                              'size-2 rounded-full',
                              dots[breakpointLines.get(line) ?? 'none'],
                              ruleLines.has(line) && 'rounded-[2px]',
                            )}
                          />
                          {number}
                        </button>
                        {codeOf(line, text)}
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
          <EditMenu
            fileEditing={fileEditing}
            onEditRule={(line, rule) => onEditBreakpointRule(source.url, line, rule)}
          />
        </ContextMenu>
        {editing !== undefined && (
          <div className="absolute inset-0 z-10 flex flex-col bg-card">
            <FileEditor
              path={syntaxPath}
              initialText={editing.text}
              initialCaret={editing.caret}
              indent={fileEditing.indent}
              onSubmit={fileEditing.submit}
              onCancel={fileEditing.cancel}
              startScroll={() => ({ top: scrollRef.current?.scrollTop ?? 0, left: scrollRef.current?.scrollLeft ?? 0 })}
              onScrollChange={(scroll) => {
                editorScroll.current = scroll;
              }}
            />
          </div>
        )}
      </div>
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

type EditMenuProps = { fileEditing: FileEditing; onEditRule: (line: number, rule: BreakpointRule) => void };

const RULE_ICONS: Readonly<Record<BreakpointRule, LucideIcon>> = { condition: Filter, logMessage: MessageSquareText };

function EditMenu({ fileEditing, onEditRule }: EditMenuProps) {
  const { t } = useTranslation();
  const { menuLine } = fileEditing;

  return (
    <ContextMenuContent>
      <ContextMenuItem
        disabled={fileEditing.restorable === undefined || !fileEditing.isEditingOn}
        onSelect={fileEditing.restore}
      >
        <Undo2 aria-hidden />
        {t('debugger.lineEdit.restore')}
      </ContextMenuItem>
      <ContextMenuSeparator />
      {BREAKPOINT_RULES.map((rule) => {
        const Icon = RULE_ICONS[rule];

        return (
          <ContextMenuItem
            key={rule}
            disabled={menuLine === undefined}
            onSelect={() => menuLine !== undefined && onEditRule(menuLine, rule)}
          >
            <Icon aria-hidden />
            {t(`debugger.breakpoints.rules.${rule}.action`)}
          </ContextMenuItem>
        );
      })}
    </ContextMenuContent>
  );
}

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
