import { describe, expect, it } from 'vitest';
import { BREAKPOINTS_SHARE, breakpointGroups, shareAt, storedShare } from './breakpoint-groups.ts';
import type { Source } from './scripts.ts';

const AUTH = 'http://localhost:9090/src/hooks/useAuth.ts';
const LOGIN = 'http://localhost:9090/src/pages/Login.tsx';

const sources = new Map<string, Source>([
  [
    AUTH,
    {
      url: AUTH,
      scriptId: '1',
      sourceIndex: 0,
      lines: ['export function useAuth() {', '    const [token, setToken] = useState();'],
    },
  ],
]);

describe('breakpointGroups', () => {
  it('groups by file, sorted by path and line, with the trimmed line as preview', () => {
    const groups = breakpointGroups(
      [
        { sourceUrl: LOGIN, line: 4 },
        { sourceUrl: AUTH, line: 1 },
        { sourceUrl: AUTH, line: 0, isOn: false },
      ],
      sources,
    );

    expect(groups.map((group) => [group.folder, group.name])).toEqual([
      ['src/hooks/', 'useAuth.ts'],
      ['src/pages/', 'Login.tsx'],
    ]);
    expect(groups[0]?.rows.map((row) => [row.breakpoint.line, row.preview])).toEqual([
      [0, 'export function useAuth() {'],
      [1, 'const [token, setToken] = useState();'],
    ]);
    expect(groups[1]?.rows[0]?.preview).toBe('');
  });
});

describe('shareAt', () => {
  it('measures from the bottom and keeps the share between the limits', () => {
    expect(shareAt(700, 1000, 1000)).toBeCloseTo(0.3);
    expect(shareAt(0, 1000, 1000)).toBe(BREAKPOINTS_SHARE.max);
    expect(shareAt(1000, 1000, 1000)).toBe(BREAKPOINTS_SHARE.min);
  });

  it('falls back to the initial share without a height or a saved number', () => {
    expect(shareAt(10, 0, 0)).toBe(BREAKPOINTS_SHARE.initial);
    expect(storedShare('tall')).toBe(BREAKPOINTS_SHARE.initial);
    expect(storedShare('0.9')).toBe(BREAKPOINTS_SHARE.max);
  });
});
