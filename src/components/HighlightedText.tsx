import { cn } from 'cn';
import type { CSSProperties } from 'react';
import { type SyntaxToken, splitTokensByRanges } from '@/lib/highlight.ts';

export type HighlightedTextProps = {
  text: string;
  ranges: readonly (readonly [number, number])[];
  tokens?: readonly SyntaxToken[] | undefined;
};

export function HighlightedText({ text, ranges, tokens }: HighlightedTextProps) {
  const pieces = splitTokensByRanges(tokens ?? [{ content: text, style: undefined }], ranges);

  return pieces.map((piece) => {
    const style = piece.style as CSSProperties | undefined;
    const color = style && 'text-(--syntax-light) dark:text-(--syntax-dark)';

    return piece.isMatch ? (
      <mark key={piece.start} style={style} className={cn('rounded-sm bg-match px-px text-foreground', color)}>
        {piece.text}
      </mark>
    ) : (
      <span key={piece.start} style={style} className={color || undefined}>
        {piece.text}
      </span>
    );
  });
}
