import { type SetStateAction, useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { storedValue } from '@/lib/stored-value.ts';

/**
 * State that is still there when the app opens again.
 */
export function useStoredValue<Value>(key: string, fallback: Value, isValue: (value: unknown) => value is Value) {
  const [value, setValue] = useState(() => storedValue(readStored(key), fallback, isValue));

  function change(next: SetStateAction<Value>) {
    setValue((current) => {
      const changed = next instanceof Function ? next(current) : next;

      writeStored(key, JSON.stringify(changed));
      return changed;
    });
  }

  return [value, change] as const;
}
