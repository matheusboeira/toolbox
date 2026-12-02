import { describe, expect, it } from 'vitest';
import { panelLayout } from './panel-layout.ts';

describe('panelLayout', () => {
  it('lays out three columns side by side', () => {
    expect(panelLayout({ filesWidth: 256, sidebarWidth: 288 })).toEqual({
      gridTemplateAreas: '"files files-handle code sidebar-handle sidebar"',
      gridTemplateColumns: '256px 1rem minmax(0, 1fr) 1rem 288px',
    });
  });

  it('leaves out hidden columns and their handles', () => {
    expect(panelLayout({ filesWidth: undefined, sidebarWidth: 288 }).gridTemplateAreas).toBe(
      '"code sidebar-handle sidebar"',
    );
    expect(panelLayout({ filesWidth: 256, sidebarWidth: undefined })).toEqual({
      gridTemplateAreas: '"files files-handle code"',
      gridTemplateColumns: '256px 1rem minmax(0, 1fr)',
    });
    expect(panelLayout({ filesWidth: undefined, sidebarWidth: undefined }).gridTemplateAreas).toBe('"code"');
  });
});
