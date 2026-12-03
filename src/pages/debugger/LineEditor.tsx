import { type KeyboardEvent, useState } from 'react';
import { TAB_SIZE } from '@/lib/code-width.ts';
import { HighlightedText } from '../search/HighlightedText.tsx';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';

export type LineEditorProps = {
  path: string;
  initialText: string;
  label: string;
  onSubmit: (text: string) => void;
  /**
   * Shift+Enter: the edit grows past this line, so the many-line editor takes over.
   */
  onAddLine: (text: string) => void;
  onCancel: () => void;
};

/**
 * The input's own text is transparent over a colored copy, so only its caret and selection show.
 */
export function LineEditor({ path, initialText, label, onSubmit, onAddLine, onCancel }: LineEditorProps) {
  const [text, setText] = useState(initialText);
  const lines = [text];
  const colored = useSyntaxColors(path, lines)?.[0];
  const isCurrent = colored?.map((token) => token.content).join('') === text;

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter' && event.shiftKey) onAddLine(text);
    if (event.key === 'Enter' && !event.shiftKey) onSubmit(text);
    if (event.key === 'Escape') onCancel();
  }

  return (
    <span className="relative min-w-0 flex-1 rounded-sm bg-background outline outline-ring">
      <span aria-hidden className="pointer-events-none whitespace-pre" style={{ tabSize: TAB_SIZE }}>
        <HighlightedText text={text} ranges={[]} tokens={isCurrent ? colored : undefined} />
      </span>
      <input
        // biome-ignore lint/a11y/noAutofocus: the field appears because the user just asked to edit this line.
        autoFocus
        value={text}
        aria-label={label}
        spellCheck={false}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={handleKey}
        onBlur={onCancel}
        style={{ tabSize: TAB_SIZE }}
        className="absolute inset-0 w-full bg-transparent p-0 text-transparent caret-foreground outline-none selection:bg-primary/30 selection:text-transparent"
      />
    </span>
  );
}
