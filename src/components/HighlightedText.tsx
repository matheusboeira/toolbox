import { cn } from 'cn';
import type { CSSProperties } from 'react';
import { type SyntaxToken, splitTokensByRanges } from '@/lib/highlight.ts';

export type HighlightedTextProps = {
  text: string;
  ranges: readonly (readonly [number, number])[];
  tokens?: readonly SyntaxToken[] | undefined;
  current?: readonly [number, number] | undefined;
};

export function HighlightedText({ text, ranges, tokens, current }: HighlightedTextProps) {
  const pieces = splitTokensByRanges(tokens ?? [{ content: text, style: undefined }], ranges);

  return pieces.map((piece) => {
    const style = piece.style as CSSProperties | undefined;
    const color = style && 'text-(--syntax-light) dark:text-(--syntax-dark)';
    const isCurrent = current !== undefined && piece.start >= current[0] && piece.start < current[1];

    return piece.isMatch ? (
      <mark
        key={piece.start}
        style={style}
        className={cn('rounded-sm px-px text-foreground', isCurrent ? 'bg-match-current' : 'bg-match', color)}
      >
        {piece.text}
      </mark>
    ) : (
      <span key={piece.start} style={style} className={color || undefined}>
        {piece.text}
      </span>
    );
  });
}
