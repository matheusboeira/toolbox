import { cn } from 'cn';
import type { KeyboardEvent } from 'react';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { indentUnit } from './code-indent.ts';
import { typeIndentKey, typeLineBreak, typePairKey } from './indent-keys.ts';
import type { BodyMode } from './mock-rules.ts';

const CODE_TEXT = 'col-start-1 row-start-1 m-0 whitespace-pre font-mono text-xs leading-5';

/**
 * Only the extension matters: it picks the grammar the colors come from.
 */
const LANGUAGE_FILES: Readonly<Record<BodyMode, string>> = { json: 'code.json', javascript: 'code.js' };

export type CodeAreaProps = {
  value: string;
  onChange: (value: string) => void;
  label: string;
  language: BodyMode;
  prefix?: string;
  suffix?: string;
  errorLine?: number | undefined;
  isExpanded: boolean;
};

/**
 * The gutter and the text scroll together, as one block, so the line numbers never drift from their lines. The
 * colored copy and the transparent textarea share one grid cell, as in the request body editor.
 */
export function CodeArea({ value, onChange, label, language, prefix, suffix, errorLine, isExpanded }: CodeAreaProps) {
  const lines = value.split('\n');
  const fixedBefore = prefix === undefined ? 0 : 1;
  const lineCount = fixedBefore + lines.length + (suffix === undefined ? 0 : 1);
  const lineNumbers = Array.from({ length: lineCount }, (_, at) => at + 1);
  const errorAt = errorLine === undefined ? undefined : errorLine + fixedBefore;
  const indent = indentUnit(lines);

  function handleKey(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (typeIndentKey(event, indent) || typePairKey(event) || event.key !== 'Enter') return;
    typeLineBreak(event, indent);
  }

  return (
    <div
      className={cn(
        'overflow-auto rounded-lg border bg-muted/40 font-mono text-xs leading-5 focus-within:border-ring',
        isExpanded ? 'min-h-0 flex-1' : 'max-h-80',
      )}
      style={{ tabSize: TAB_SIZE }}
    >
      <div className={cn('grid min-w-fit grid-cols-[auto_1fr] py-1.5', isExpanded ? 'min-h-full' : 'min-h-40')}>
        <div aria-hidden className="select-none px-2 text-right text-muted-foreground/70 tabular-nums">
          {lineNumbers.map((lineNumber) => (
            <div key={lineNumber} className={cn(lineNumber === errorAt && 'text-destructive')}>
              {lineNumber}
            </div>
          ))}
        </div>
        <div className="flex flex-col pr-2">
          {prefix !== undefined && <div className="whitespace-pre text-muted-foreground">{prefix}</div>}
          <div className={cn('grid', suffix === undefined && 'flex-1')}>
            <ColoredLines lines={lines} language={language} />
            <textarea
              value={value}
              onChange={(event) => onChange(event.target.value)}
              onKeyDown={handleKey}
              aria-label={label}
              spellCheck={false}
              wrap="off"
              className={`${CODE_TEXT} resize-none overflow-hidden bg-transparent text-transparent caret-foreground outline-none selection:bg-primary/40 selection:text-transparent`}
            />
          </div>
          {suffix !== undefined && <div className="text-muted-foreground">{suffix}</div>}
        </div>
      </div>
    </div>
  );
}

function ColoredLines({ lines, language }: { lines: readonly string[]; language: BodyMode }) {
  const colored = useSyntaxColors(LANGUAGE_FILES[language], lines);

  return (
    <pre aria-hidden className={CODE_TEXT}>
      {lines.map((line, index) => {
        const lineNumber = index + 1;
        const tokens = colored?.[index];
        const isCurrent = tokens?.map((token) => token.content).join('') === line;

        return (
          <div key={lineNumber}>
            <HighlightedText text={line} ranges={[]} tokens={isCurrent ? tokens : undefined} />
            {line === '' && '\n'}
          </div>
        );
      })}
    </pre>
  );
}
