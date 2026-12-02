import { FILES_COLUMN, SIDEBAR_COLUMN } from './column-widths.ts';
import { panelLayout } from './panel-layout.ts';
import { useColumnWidth } from './useColumnWidth.ts';

export type OpenPanels = { isFilesOpen: boolean; isSidebarOpen: boolean };

export function usePanelLayout({ isFilesOpen, isSidebarOpen }: OpenPanels) {
  const [filesWidth, setFilesWidth] = useColumnWidth('toolbox.debugger.filesWidth', FILES_COLUMN);
  const [sidebarWidth, setSidebarWidth] = useColumnWidth('toolbox.debugger.sidebarWidth', SIDEBAR_COLUMN);

  return {
    style: panelLayout({
      filesWidth: isFilesOpen ? filesWidth : undefined,
      sidebarWidth: isSidebarOpen ? sidebarWidth : undefined,
    }),
    files: { width: filesWidth, onChange: setFilesWidth },
    sidebar: { width: sidebarWidth, onChange: setSidebarWidth },
  };
}
