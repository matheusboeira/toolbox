import { useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

export function usePanelOpen(key: string) {
  const [isOpen, setIsOpen] = useState(() => readStored(key) !== 'false');

  function setOpen(isOn: boolean) {
    writeStored(key, String(isOn));
    setIsOpen(isOn);
  }

  return [isOpen, () => setOpen(!isOpen), () => setOpen(true)] as const;
}
