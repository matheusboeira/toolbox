/**
 * A hidden column has no width; the handles' 1rem tracks also make the gaps between the panels.
 */
export type ShownColumns = { filesWidth: number | undefined; sidebarWidth: number | undefined };

type Track = { area: string; size: string };

const HANDLE_TRACK = '1rem';

export function panelLayout({ filesWidth, sidebarWidth }: ShownColumns) {
  const tracks: Track[] = [
    ...(filesWidth === undefined
      ? []
      : [
          { area: 'files', size: `${filesWidth}px` },
          { area: 'files-handle', size: HANDLE_TRACK },
        ]),
    { area: 'code', size: 'minmax(0, 1fr)' },
    ...(sidebarWidth === undefined
      ? []
      : [
          { area: 'sidebar-handle', size: HANDLE_TRACK },
          { area: 'sidebar', size: `${sidebarWidth}px` },
        ]),
  ];

  return {
    gridTemplateAreas: `"${tracks.map((track) => track.area).join(' ')}"`,
    gridTemplateColumns: tracks.map((track) => track.size).join(' '),
  };
}
