import { PanelLeft, PanelRight } from 'lucide-react';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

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
      <Toggle pressed={isFilesOpen} onPressedChange={onToggleFiles} aria-label={filesLabel} title={filesLabel}>
        <PanelLeft aria-hidden />
      </Toggle>
      <Toggle pressed={isSidebarOpen} onPressedChange={onToggleSidebar} aria-label={sidebarLabel} title={sidebarLabel}>
        <PanelRight aria-hidden />
      </Toggle>
    </div>
  );
}
