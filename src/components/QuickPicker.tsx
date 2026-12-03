import { cn } from 'cn';
import type { LucideIcon } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';

/**
 * `ranges` mark the characters of `label` the query matched; `hint` is a shortcut shown at the end of the row.
 */
export type PickerItem = {
  id: string;
  label: string;
  ranges: readonly (readonly [number, number])[];
  detail?: string | undefined;
  icon?: LucideIcon | undefined;
  hint?: string | undefined;
};

export type QuickPickerProps = {
  title: string;
  placeholder: string;
  emptyText: string;
  query: string;
  onQueryChange: (query: string) => void;
  items: readonly PickerItem[];
  onPick: (id: string) => void;
  onClose: () => void;
};

const MOVES: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1 };

/**
 * A dialog near the top of the window that filters a list as you type: arrows move, Enter picks, Escape closes.
 */
export function QuickPicker({ title, placeholder, emptyText, query, items, ...actions }: QuickPickerProps) {
  const [selected, setSelected] = useState(0);
  const [seenItems, setSeenItems] = useState(items);
  const listRef = useRef<HTMLUListElement>(null);
  const current = Math.min(selected, items.length - 1);

  if (items !== seenItems) {
    setSeenItems(items);
    setSelected(0);
  }

  useEffect(() => {
    listRef.current?.querySelector(`[data-index="${current}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [current]);

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    const move = MOVES[event.key];
    const item = items[current];

    if (move !== undefined) {
      event.preventDefault();
      setSelected((current + move + items.length) % Math.max(items.length, 1));
    }
    if (event.key === 'Enter' && item !== undefined) actions.onPick(item.id);
  }

  return (
    <Dialog open onOpenChange={(isOpen) => !isOpen && actions.onClose()}>
      <DialogContent
        showCloseButton={false}
        aria-describedby={undefined}
        className="top-24 translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-xl"
      >
        <DialogTitle className="sr-only">{title}</DialogTitle>
        <div className="border-b p-2">
          <SearchInput
            autoFocus
            value={query}
            onValueChange={actions.onQueryChange}
            onKeyDown={handleKey}
            placeholder={placeholder}
            aria-label={placeholder}
            className="border-0 shadow-none focus-visible:ring-0 dark:bg-transparent"
          />
        </div>
        {items.length === 0 ? (
          <p className="p-4 text-muted-foreground">{emptyText}</p>
        ) : (
          <ul ref={listRef} aria-label={title} className="flex max-h-96 flex-col overflow-y-auto p-1.5">
            {items.map((item, index) => (
              <PickerRow
                key={item.id}
                item={item}
                index={index}
                isSelected={index === current}
                onPick={() => actions.onPick(item.id)}
              />
            ))}
          </ul>
        )}
      </DialogContent>
    </Dialog>
  );
}

type PickerRowProps = { item: PickerItem; index: number; isSelected: boolean; onPick: () => void };

function PickerRow({ item, index, isSelected, onPick }: PickerRowProps) {
  const Icon = item.icon;

  return (
    <li data-index={index}>
      <button
        type="button"
        tabIndex={-1}
        aria-current={isSelected || undefined}
        title={item.detail}
        onClick={onPick}
        className={cn(
          'flex w-full min-w-0 items-center gap-2 rounded-md px-2 py-1.5 text-left hover:bg-accent',
          isSelected && 'bg-selected hover:bg-selected',
        )}
      >
        {Icon !== undefined && <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />}
        <span className="shrink-0">
          <HighlightedText text={item.label} ranges={item.ranges} />
        </span>
        <span className="min-w-0 flex-1 truncate text-muted-foreground text-xs">{item.detail}</span>
        {item.hint !== undefined && <Kbd>{item.hint}</Kbd>}
      </button>
    </li>
  );
}
