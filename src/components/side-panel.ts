import { createContext, use, useEffect, useEffectEvent, useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

export const SIDE_PANELS = ['files', 'search', 'edited'] as const;

const PANEL_KEY = 'toolbox.sidePanel';

const CLOSED = 'closed';

/**
 * The column the activity bar opens beside the code, as in VS Code: `panel` is undefined while it is closed, and
 * `counts` are the badges a page puts on the panels' icons.
 */
export type SidePanelState = {
  panel: SidePanel | undefined;
  counts: Partial<Record<SidePanel, number>>;
  show: (panel: SidePanel) => void;
  toggle: (panel: SidePanel) => void;
  onCountChange: (panel: SidePanel, count: number | undefined) => void;
};

export const SidePanelContext = createContext<SidePanelState>({
  panel: 'files',
  counts: {},
  show: () => undefined,
  toggle: () => undefined,
  onCountChange: () => undefined,
});

export const useSidePanel = (): SidePanelState => use(SidePanelContext);

function storedPanel(): SidePanel | undefined {
  const saved = readStored(PANEL_KEY);

  return saved === undefined ? 'files' : SIDE_PANELS.find((panel) => panel === saved);
}

const isToggleKey = (event: KeyboardEvent): boolean =>
  event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'b';

/**
 * Ctrl+B closes the panel and opens the last one again, as in VS Code.
 */
export function useSidePanelState(): SidePanelState {
  const [panel, setPanel] = useState(storedPanel);
  const [lastPanel, setLastPanel] = useState<SidePanel>(panel ?? 'files');
  const [counts, setCounts] = useState<Partial<Record<SidePanel, number>>>({});

  function change(next: SidePanel | undefined) {
    writeStored(PANEL_KEY, next ?? CLOSED);
    setPanel(next);
    if (next !== undefined) setLastPanel(next);
  }

  const toggleLast = useEffectEvent(() => change(panel === undefined ? lastPanel : undefined));

  useEffect(() => {
    function toggleOnKey(event: KeyboardEvent) {
      if (!isToggleKey(event)) return;

      event.preventDefault();
      toggleLast();
    }

    window.addEventListener('keydown', toggleOnKey);
    return () => window.removeEventListener('keydown', toggleOnKey);
  }, []);

  return {
    panel,
    counts,
    show: change,
    toggle: (picked) => change(panel === picked ? undefined : picked),
    onCountChange: (counted, count) =>
      setCounts((current) => (current[counted] === count ? current : { ...current, [counted]: count })),
  };
}

export type SidePanel = (typeof SIDE_PANELS)[number];
