import { Check } from 'lucide-react';
import { type KeyboardEvent, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { useDebouncedValue } from '@/components/useDebouncedValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { typeIndentKey, typeLineBreak, typePairKey } from './indent-keys.ts';

const TEXT = 'col-start-1 row-start-1 m-0 whitespace-pre p-0 font-mono text-xs leading-relaxed';

const RECOLOR_DELAY_MILLISECONDS = 300;

export type FileEditorProps = {
  path: string;
  initialText: string;
  /**
   * The file's indent step, typed by Tab and kept by Enter.
   */
  indent: string;
  initialCaret: number;
  onSubmit: (text: string) => void;
  onCancel: () => void;
  /**
   * Read once on opening: the editor starts scrolled as the lines under it, so nothing moves.
   */
  startScroll: () => ScrollSpot;
  onScrollChange: (scroll: ScrollSpot) => void;
};

export type ScrollSpot = { top: number; left: number };

/**
 * Both layers share one grid cell, so the colored copy sizes the box and the transparent textarea stretches over it.
 */
export function FileEditor({
  path,
  initialText,
  indent,
  initialCaret,
  onSubmit,
  onCancel,
  startScroll,
  onScrollChange,
}: FileEditorProps) {
  const { t } = useTranslation();
  const [text, setText] = useState(initialText);
  const lines = text.split('\n');
  const coloredText = useDebouncedValue(text, RECOLOR_DELAY_MILLISECONDS);
  const colored = useSyntaxColors(path, coloredText.split('\n'));
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const placeOnOpen = useEffectEvent(() => {
    const field = fieldRef.current;
    const scroller = scrollRef.current;
    if (field === null || scroller === null) return;

    const { top, left } = startScroll();
    field.setSelectionRange(initialCaret, initialCaret);
    field.focus({ preventScroll: true });
    scroller.scrollTop = top;
    scroller.scrollLeft = left;
  });

  useLayoutEffect(() => {
    placeOnOpen();
  }, []);

  function handleKey(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === 'Escape') onCancel();
    if (typeIndentKey(event, indent) || typePairKey(event) || event.key !== 'Enter') return;

    if (event.ctrlKey || event.metaKey) {
      event.preventDefault();
      onSubmit(text);
      return;
    }
    typeLineBreak(event, indent);
  }

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div
        ref={scrollRef}
        onScroll={(event) =>
          onScrollChange({ top: event.currentTarget.scrollTop, left: event.currentTarget.scrollLeft })
        }
        className="min-h-0 flex-1 overflow-auto pt-2 pb-14 font-mono text-xs leading-relaxed"
      >
        <div className="flex w-max min-w-full pr-4">
          <div aria-hidden className="w-16 shrink-0 select-none pr-3 text-right text-muted-foreground tabular-nums">
            {lines.map((_, index) => {
              const number = index + 1;
              return <div key={number}>{number}</div>;
            })}
          </div>
          <div className="grid flex-1" style={{ tabSize: TAB_SIZE }}>
            <pre aria-hidden className={TEXT}>
              {lines.map((line, index) => {
                const number = index + 1;
                const tokens = colored?.[index];
                const isCurrent = tokens?.map((token) => token.content).join('') === line;

                return (
                  <div key={number}>
                    <HighlightedText text={line} ranges={[]} tokens={isCurrent ? tokens : undefined} />
                    {line === '' && '\n'}
                  </div>
                );
              })}
            </pre>
            <textarea
              ref={fieldRef}
              value={text}
              aria-label={t('debugger.lineEdit.label')}
              spellCheck={false}
              wrap="off"
              onChange={(event) => setText(event.target.value)}
              onKeyDown={handleKey}
              className={`${TEXT} resize-none overflow-hidden bg-transparent text-transparent caret-foreground outline-none selection:bg-primary/40 selection:text-transparent`}
            />
          </div>
        </div>
      </div>
      <div className="absolute right-5 bottom-3 flex gap-1 rounded-lg border bg-popover p-1 shadow-md">
        <Button type="button" size="xs" onClick={() => onSubmit(text)}>
          <Check aria-hidden />
          {t('debugger.lineEdit.apply')}
          <Kbd className="bg-primary-foreground/20 text-primary-foreground">Ctrl+Enter</Kbd>
        </Button>
        <Button type="button" variant="ghost" size="xs" onClick={onCancel}>
          {t('debugger.lineEdit.cancel')}
          <Kbd>Esc</Kbd>
        </Button>
      </div>
    </div>
  );
}
