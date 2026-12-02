import { cn } from 'cn';
import { PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Virtualizer, type VirtualizerHandle } from 'virtua';
import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE, widestLine } from '@/lib/code-width.ts';
import { findInLines, rangesByLine } from '../search/find-in-lines.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import type { Breakpoint, Source } from './scripts.ts';

export type SourceViewProps = {
  source: Source | undefined;
  pausedLine: number | undefined;
  revealLine: number | undefined;
  highlight: string;
  breakpoints: readonly Breakpoint[];
  onToggleBreakpoint: (sourceUrl: string, line: number) => void;
  isFilesOpen: boolean;
  onToggleFiles: () => void;
};

/**
 * The gutter's `w-16` plus the row's `pr-4`, beside the widest line.
 */
const LINE_GUTTER = '5rem';

export function SourceView({ source, isFilesOpen, onToggleFiles, ...lines }: SourceViewProps) {
  const { t } = useTranslation();
  const toggleLabel = t(isFilesOpen ? 'debugger.files.hide' : 'debugger.files.show');
  const ToggleIcon = isFilesOpen ? PanelLeftClose : PanelLeftOpen;

  return (
    <section
      aria-label={t('debugger.code')}
      className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card"
    >
      <header className="flex min-w-0 items-center gap-2 border-b py-1.5 pr-4 pl-1.5">
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-pressed={isFilesOpen}
          aria-label={toggleLabel}
          title={toggleLabel}
          onClick={onToggleFiles}
        >
          <ToggleIcon aria-hidden />
        </Button>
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

type CodeLinesProps = Omit<SourceViewProps, 'source' | 'isFilesOpen' | 'onToggleFiles'> & { source: Source };

function CodeLines({ source, pausedLine, revealLine, highlight, breakpoints, onToggleBreakpoint }: CodeLinesProps) {
  const { t } = useTranslation();
  const listRef = useRef<VirtualizerHandle>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const syntaxLines = useSyntaxColors(source.url.replace(/[?#].*$/, ''), source.lines);
  const highlights = rangesByLine(findInLines(source.lines, highlight.trim()));
  const breakpointLines = new Set(
    breakpoints.filter((breakpoint) => breakpoint.sourceUrl === source.url).map((breakpoint) => breakpoint.line),
  );
  useEffect(() => {
    if (revealLine !== undefined) listRef.current?.scrollToIndex(revealLine, { align: 'center' });
  }, [revealLine]);

  return (
    <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto py-2 font-mono text-xs leading-relaxed">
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
                className={cn(
                  'flex pr-4',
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
                <span className="whitespace-pre" style={{ tabSize: TAB_SIZE }}>
                  <HighlightedText text={text} ranges={highlights.get(line) ?? []} tokens={syntaxLines?.[line]} />
                </span>
              </div>
            );
          })}
        </Virtualizer>
      </div>
    </div>
  );
}
