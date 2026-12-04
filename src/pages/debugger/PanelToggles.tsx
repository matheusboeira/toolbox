import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

const PANEL_SIDE = { divider: 15, panelX: 15 } as const;

const PANEL_WIDTH = 6;

export type PanelTogglesProps = {
  isSidebarOpen: boolean;
  onToggleSidebar: () => void;
};

/**
 * The column on the left opens from the activity bar; this shows or hides the one on the right.
 */
export function PanelToggles({ isSidebarOpen, onToggleSidebar }: PanelTogglesProps) {
  const { t } = useTranslation();
  const label = t(isSidebarOpen ? 'debugger.sidebar.hide' : 'debugger.sidebar.show');

  return (
    <Button
      type="button"
      variant="outline"
      size="icon"
      aria-pressed={isSidebarOpen}
      aria-label={label}
      title={label}
      onClick={onToggleSidebar}
    >
      <PanelIcon isOpen={isSidebarOpen} />
    </Button>
  );
}

/**
 * The window outline with the panel's column filled while it is open, as VS Code draws its layout toggles.
 */
function PanelIcon({ isOpen }: { isOpen: boolean }) {
  const { divider, panelX } = PANEL_SIDE;

  return (
    <svg
      aria-hidden
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {isOpen && <rect x={panelX} y={3} width={PANEL_WIDTH} height={18} rx={2} fill="currentColor" stroke="none" />}
      <rect x={3} y={3} width={18} height={18} rx={2} />
      <path d={`M${divider} 3v18`} />
    </svg>
  );
}
