import { Button } from '@/components/ui/button.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

const PANEL_SIDES = { left: { divider: 9, panelX: 3 }, right: { divider: 15, panelX: 15 } } as const;

const PANEL_WIDTH = 6;

export type PanelTogglesProps = {
  isFilesOpen: boolean;
  onToggleFiles: () => void;
  isSidebarOpen: boolean;
  onToggleSidebar: () => void;
};

export function PanelToggles({ isFilesOpen, onToggleFiles, isSidebarOpen, onToggleSidebar }: PanelTogglesProps) {
  const { t } = useTranslation();
  const filesLabel = t(isFilesOpen ? 'debugger.files.hide' : 'debugger.files.show');
  const sidebarLabel = t(isSidebarOpen ? 'debugger.sidebar.hide' : 'debugger.sidebar.show');

  return (
    <div className="flex shrink-0 items-center gap-1">
      <PanelButton side="left" isOpen={isFilesOpen} label={filesLabel} onToggle={onToggleFiles} />
      <PanelButton side="right" isOpen={isSidebarOpen} label={sidebarLabel} onToggle={onToggleSidebar} />
    </div>
  );
}

type PanelButtonProps = { side: keyof typeof PANEL_SIDES; isOpen: boolean; label: string; onToggle: () => void };

function PanelButton({ side, isOpen, label, onToggle }: PanelButtonProps) {
  return (
    <Button
      type="button"
      variant="outline"
      size="icon"
      aria-pressed={isOpen}
      aria-label={label}
      title={label}
      onClick={onToggle}
    >
      <PanelIcon side={side} isOpen={isOpen} />
    </Button>
  );
}

/**
 * The window outline with the panel's column filled while it is open, as VS Code draws its layout toggles.
 */
function PanelIcon({ side, isOpen }: Pick<PanelButtonProps, 'side' | 'isOpen'>) {
  const { divider, panelX } = PANEL_SIDES[side];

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
