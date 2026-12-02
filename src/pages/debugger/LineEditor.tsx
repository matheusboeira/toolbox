import type { KeyboardEvent } from 'react';
import { TAB_SIZE } from '@/lib/code-width.ts';

export type LineEditorProps = {
  initialText: string;
  label: string;
  onSubmit: (text: string) => void;
  onCancel: () => void;
};

export function LineEditor({ initialText, label, onSubmit, onCancel }: LineEditorProps) {
  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter') onSubmit(event.currentTarget.value);
    if (event.key === 'Escape') onCancel();
  }

  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: the field appears because the user just asked to edit this line.
      autoFocus
      defaultValue={initialText}
      aria-label={label}
      spellCheck={false}
      onKeyDown={handleKey}
      onBlur={onCancel}
      style={{ tabSize: TAB_SIZE }}
      className="min-w-0 flex-1 rounded-sm bg-background font-mono outline outline-ring"
    />
  );
}
