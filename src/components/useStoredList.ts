import { useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

function storedList<Item>(key: string, isItem: (value: unknown) => value is Item): Item[] {
  const saved = readStored(key);
  if (saved === undefined) return [];

  try {
    const parsed: unknown = JSON.parse(saved);

    return Array.isArray(parsed) ? parsed.filter(isItem) : [];
  } catch (error) {
    if (error instanceof SyntaxError) return [];
    throw error;
  }
}

export function useStoredList<Item>(key: string, isItem: (value: unknown) => value is Item) {
  const [list, setList] = useState(() => storedList(key, isItem));

  function update(change: (current: Item[]) => Item[]) {
    setList((current) => {
      const next = change(current);

      writeStored(key, JSON.stringify(next));
      return next;
    });
  }

  return { list, update };
}
