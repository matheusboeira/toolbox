import { cn } from 'cn';
import { LoaderCircle } from 'lucide-react';
import { type ComponentProps, type FocusEvent, type KeyboardEvent, useEffect, useState } from 'react';
import { Input } from '@/components/ui/input.tsx';

export const SEARCH_DELAY_MILLISECONDS = 750;

export type SearchInputProps = Omit<ComponentProps<typeof Input>, 'type' | 'value' | 'onChange'> & {
  value: string;
  onValueChange: (value: string) => void;
  delayMilliseconds?: number;
  /**
   * Where the waiting spinner sits, for a field with controls of its own at its end.
   */
  pendingClassName?: string;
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
  pendingClassName,
  className,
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

  const isPending = text !== value;

  return (
    <div className="relative w-full min-w-0">
      <Input
        type="search"
        spellCheck={false}
        autoComplete="off"
        {...props}
        aria-busy={isPending}
        className={cn(isPending && '[&::-webkit-search-cancel-button]:hidden', className)}
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={handleKey}
        onBlur={handleBlur}
      />
      {isPending && (
        <LoaderCircle
          aria-hidden
          className={cn(
            'pointer-events-none absolute top-1/2 right-2.5 size-3.5 -translate-y-1/2 animate-spin text-muted-foreground motion-reduce:animate-none',
            pendingClassName,
          )}
        />
      )}
    </div>
  );
}
