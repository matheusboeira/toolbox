import { useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

export function usePanelOpen(key: string) {
  const [isOpen, setIsOpen] = useState(() => readStored(key) !== 'false');

  function toggle() {
    writeStored(key, String(!isOpen));
    setIsOpen(!isOpen);
  }

  return [isOpen, toggle] as const;
}
