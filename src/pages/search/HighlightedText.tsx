import { splitByRanges } from '@/lib/highlight.ts';

export type HighlightedTextProps = {
  text: string;
  ranges: readonly (readonly [number, number])[];
};

export function HighlightedText({ text, ranges }: HighlightedTextProps) {
  return splitByRanges(text, ranges).map((piece) =>
    piece.isMatch ? (
      <mark key={piece.start} className="rounded-sm bg-match px-px text-foreground">
        {piece.text}
      </mark>
    ) : (
      <span key={piece.start}>{piece.text}</span>
    ),
  );
}
