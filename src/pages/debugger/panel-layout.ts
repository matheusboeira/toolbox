/**
 * A hidden column has no width; the handles' 1rem tracks also make the gaps between the panels.
 */
export type ShownColumns = { filesWidth: number | undefined; sidebarWidth: number | undefined };

type Track = { area: string; searchRowArea: string; size: string };

const HANDLE_TRACK = '1rem';

/**
 * The search bar spans every column left of the sidebar, which runs the full height.
 */
export function panelLayout({ filesWidth, sidebarWidth }: ShownColumns) {
  const tracks: Track[] = [
    ...(filesWidth === undefined
      ? []
      : [
          { area: 'files', searchRowArea: 'search', size: `${filesWidth}px` },
          { area: 'files-handle', searchRowArea: 'search', size: HANDLE_TRACK },
        ]),
    { area: 'code', searchRowArea: 'search', size: 'minmax(0, 1fr)' },
    ...(sidebarWidth === undefined
      ? []
      : [
          { area: 'sidebar-handle', searchRowArea: 'sidebar-handle', size: HANDLE_TRACK },
          { area: 'sidebar', searchRowArea: 'sidebar', size: `${sidebarWidth}px` },
        ]),
  ];
  const row = (pick: (track: Track) => string) => `"${tracks.map(pick).join(' ')}"`;

  return {
    gridTemplateAreas: `${row((track) => track.searchRowArea)} ${row((track) => track.area)}`,
    gridTemplateColumns: tracks.map((track) => track.size).join(' '),
  };
}
