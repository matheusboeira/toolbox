import { describe, expect, it } from 'vitest';
import {
  close,
  follow,
  goBack,
  goForward,
  NO_OPEN_FILES,
  type OpenFiles,
  pin,
  recentUrls,
  visit,
  visitDefinition,
  visitPinned,
} from './open-files.ts';

const A = { url: 'http://x/a.ts', line: 1 };
const B = { url: 'http://x/b.ts', line: 2 };
const C = { url: 'http://x/c.ts', line: undefined };

const urls = (files: OpenFiles) => files.tabs.map((tab) => tab.url);

describe('open files', () => {
  it('counts a visit to the place already open as another reveal, without a history entry', () => {
    const visited = visit(NO_OPEN_FILES, A);
    const again = visit(visited, A);

    expect(again.reveals).toBe(visited.reveals + 1);
    expect(again.back).toEqual(visited.back);
  });

  it('replaces the preview tab and keeps pinned ones', () => {
    const previewed = visit(visit(NO_OPEN_FILES, A), B);
    expect(urls(previewed)).toEqual([B.url]);

    const pinned = visit(pin(visit(NO_OPEN_FILES, A), A.url), B);
    expect(urls(visit(pinned, C))).toEqual([A.url, C.url]);
  });

  it('opens a pinned tab beside the preview, without replacing it', () => {
    const previewed = visit(NO_OPEN_FILES, A);
    const opened = visitPinned(previewed, B);

    expect(opened.tabs).toEqual([
      { url: A.url, isPinned: false },
      { url: B.url, isPinned: true },
    ]);
    expect(opened.current).toEqual(B);
    expect(urls(visit(opened, C))).toEqual([C.url, B.url]);
  });

  it('opens a definition in another file in a tab of its own, keeping the previewed file open', () => {
    const previewed = visit(NO_OPEN_FILES, A);
    const opened = visitDefinition(previewed, { url: A.url, line: 9 }, B);

    expect(opened.tabs).toEqual([
      { url: A.url, isPinned: false },
      { url: B.url, isPinned: true },
    ]);
    expect(opened.current).toEqual(B);
    expect(goBack(opened).current).toEqual({ url: A.url, line: 9 });
  });

  it('goes to a definition in the same file without pinning its tab', () => {
    const opened = visitDefinition(visit(NO_OPEN_FILES, A), { url: A.url, line: 9 }, { url: A.url, line: 3 });

    expect(opened.tabs).toEqual([{ url: A.url, isPinned: false }]);
  });

  it('goes back and forward through visits, and a new visit drops the forward ones', () => {
    const visited = visit(visit(visit(NO_OPEN_FILES, A), B), C);
    const back = goBack(goBack(visited));

    expect(back.current).toEqual(A);
    expect(goForward(back).current).toEqual(B);
    expect(visit(back, C).forward).toEqual([]);
    expect(goBack(NO_OPEN_FILES)).toBe(NO_OPEN_FILES);
  });

  it('follows the paused line without history', () => {
    const followed = follow(visit(NO_OPEN_FILES, A), { ...A, line: 5 });

    expect(followed.back).toEqual([]);
    expect(goBack(visit(followed, B)).current).toEqual({ ...A, line: 5 });
  });

  it('shows a neighbor when the shown file closes', () => {
    const files = visit(pin(pin(pin(NO_OPEN_FILES, A.url), B.url), C.url), B);

    expect(close(files, B.url).current).toEqual({ url: C.url, line: undefined });
    expect(close(close(files, C.url), B.url).current).toEqual({ url: A.url, line: undefined });
    expect(close(files, A.url).current).toEqual(B);
  });
});

describe('recentUrls', () => {
  it('lists the files left, newest first, once each, among those still loaded', () => {
    const files = ['a', 'b', 'a', 'gone', 'c'].reduce<OpenFiles>(
      (current, url) => visit(current, { url, line: undefined }),
      NO_OPEN_FILES,
    );

    expect(recentUrls(close(files, 'c'), (url) => url !== 'gone')).toEqual(['a', 'b']);
  });
});
