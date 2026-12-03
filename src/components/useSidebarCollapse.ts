import { useEffect, useState, useSyncExternalStore } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

const STORAGE_KEY = 'toolbox.sidebar.isCollapsed';

const NARROW_QUERY = '(max-width: 1023px)';

function subscribeToWidth(onChange: () => void): () => void {
  const query = window.matchMedia(NARROW_QUERY);

  query.addEventListener('change', onChange);

  return () => query.removeEventListener('change', onChange);
}

const isNarrowWindow = (): boolean => window.matchMedia(NARROW_QUERY).matches;

function flip(current: boolean): boolean {
  writeStored(STORAGE_KEY, String(!current));

  return !current;
}

export function useSidebarCollapse() {
  const [isCollapsedChoice, setIsCollapsedChoice] = useState(() => readStored(STORAGE_KEY) !== 'false');
  const isNarrow = useSyncExternalStore(subscribeToWidth, isNarrowWindow);
  const isCollapsed = isNarrow || isCollapsedChoice;

  useEffect(() => {
    function toggleOnShortcut(event: KeyboardEvent) {
      if (!(event.ctrlKey && event.key.toLowerCase() === 'b')) return;

      event.preventDefault();
      setIsCollapsedChoice(flip);
    }

    window.addEventListener('keydown', toggleOnShortcut);

    return () => window.removeEventListener('keydown', toggleOnShortcut);
  }, []);

  function toggle() {
    setIsCollapsedChoice(flip);
  }

  return { isCollapsed, isNarrow, toggle };
}
