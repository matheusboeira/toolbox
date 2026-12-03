import { type ComponentProps, type FocusEvent, type KeyboardEvent, useEffect, useState } from 'react';
import { Input } from '@/components/ui/input.tsx';

export const SEARCH_DELAY_MILLISECONDS = 200;

export type SearchInputProps = Omit<ComponentProps<typeof Input>, 'type' | 'value' | 'onChange'> & {
  value: string;
  onValueChange: (value: string) => void;
  delayMilliseconds?: number;
};

/**
 * Shows each key at once but hands the text on only after a pause in typing, or right away on Enter or leaving the
 * field, so closing it never loses what was typed.
 * A `value` changed from outside (cleared, restored) replaces what is typed.
 */
export function SearchInput({
  value,
  onValueChange,
  delayMilliseconds = SEARCH_DELAY_MILLISECONDS,
  onKeyDown,
  onBlur,
  ...props
}: SearchInputProps) {
  const [text, setText] = useState(value);
  const [seenValue, setSeenValue] = useState(value);

  if (value !== seenValue) {
    setSeenValue(value);
    setText(value);
  }

  useEffect(() => {
    if (text === value) return;

    const timer = setTimeout(() => onValueChange(text), delayMilliseconds);

    return () => clearTimeout(timer);
  }, [text, value, onValueChange, delayMilliseconds]);

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter' && text !== value) onValueChange(text);
    onKeyDown?.(event);
  }

  function handleBlur(event: FocusEvent<HTMLInputElement>) {
    if (text !== value) onValueChange(text);
    onBlur?.(event);
  }

  return (
    <Input
      type="search"
      spellCheck={false}
      autoComplete="off"
      {...props}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onKeyDown={handleKey}
      onBlur={handleBlur}
    />
  );
}
