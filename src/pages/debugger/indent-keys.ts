import type { KeyboardEvent } from 'react';
import {
  closerFor,
  indentBlock,
  lineBreak,
  lineStart,
  outdentBlock,
  outdentLength,
  selectedLines,
  stepsOverCloser,
} from './code-indent.ts';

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

function shiftLines(field: CodeField, unit: string, reshape: (block: string, unit: string) => string) {
  const { start, end } = selectedLines(field.value, field.selectionStart ?? 0, field.selectionEnd ?? 0);
  const block = field.value.slice(start, end);
  const shifted = reshape(block, unit);
  if (shifted === block) return;

  field.setSelectionRange(start, end);
  typeText(shifted);
  field.setSelectionRange(start, start + shifted.length);
}

const spansLines = (field: CodeField): boolean =>
  field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0).includes('\n');

/**
 * Tab indents one step and Shift+Tab takes one back, instead of moving the focus, on every selected line when the
 * selection spans lines; tells whether it handled the key.
 */
export function typeIndentKey(event: KeyboardEvent<CodeField>, unit: string): boolean {
  if (event.key !== 'Tab') return false;

  event.preventDefault();
  const field = event.currentTarget;
  if (spansLines(field)) {
    shiftLines(field, unit, event.shiftKey ? outdentBlock : indentBlock);
    return true;
  }
  if (event.shiftKey) outdent(field, unit);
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
