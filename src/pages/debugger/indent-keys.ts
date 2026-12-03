import type { KeyboardEvent } from 'react';
import { closerFor, lineBreak, lineStart, outdentLength, stepsOverCloser } from './code-indent.ts';

type CodeField = HTMLTextAreaElement | HTMLInputElement;

/**
 * `execCommand` is deprecated, but it is the only way to change a field that keeps the browser's own undo (Ctrl+Z).
 */
const typeText = (text: string) => document.execCommand('insertText', false, text);

function outdent(field: CodeField, unit: string) {
  const caret = field.selectionStart ?? 0;
  const start = lineStart(field.value, caret);
  const length = outdentLength(field.value, caret, unit);
  if (length === 0) return;

  field.setSelectionRange(start, start + length);
  document.execCommand('delete');
  field.setSelectionRange(Math.max(start, caret - length), Math.max(start, caret - length));
}

/**
 * Tab indents one step and Shift+Tab takes one back, instead of moving the focus; tells whether it handled the key.
 */
export function typeIndentKey(event: KeyboardEvent<CodeField>, unit: string): boolean {
  if (event.key !== 'Tab') return false;

  event.preventDefault();
  if (event.shiftKey) outdent(event.currentTarget, unit);
  else typeText(unit);
  return true;
}

const moveCaret = (field: CodeField, position: number) => field.setSelectionRange(position, position);

export function typeLineBreak(event: KeyboardEvent<HTMLTextAreaElement>, unit: string) {
  const field = event.currentTarget;
  const caret = field.selectionStart;
  const { typed, caretOffset } = lineBreak(field.value, caret, unit);

  event.preventDefault();
  typeText(typed);
  moveCaret(field, caret + caretOffset);
}

/**
 * An opening bracket types its closer too, with the caret between; a closer steps over the one already there.
 * Tells whether it handled the key; with text selected, the key types as usual.
 */
export function typePairKey(event: KeyboardEvent<CodeField>): boolean {
  const field = event.currentTarget;
  const caret = field.selectionStart ?? 0;
  if (caret !== field.selectionEnd) return false;

  const closer = closerFor(event.key, field.value, caret);
  const stepsOver = stepsOverCloser(event.key, field.value, caret);
  if (closer === undefined && !stepsOver) return false;

  event.preventDefault();
  if (closer !== undefined) typeText(`${event.key}${closer}`);
  moveCaret(field, caret + 1);
  return true;
}
