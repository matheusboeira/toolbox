import { useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { type ColumnLimits, storedWidth } from './column-widths.ts';

export function useColumnWidth(key: string, limits: ColumnLimits) {
  const [width, setWidth] = useState(() => storedWidth(readStored(key), limits));

  function changeWidth(next: number) {
    setWidth(next);
    writeStored(key, String(next));
  }

  return [width, changeWidth] as const;
}
