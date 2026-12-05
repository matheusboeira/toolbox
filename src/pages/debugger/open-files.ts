import { hasShapeOf, isListOf } from '@/lib/stored-value.ts';
import { hasChanges, type LineEdit } from './line-edit.ts';

export type Place = { url: string; line: number | undefined };

/**
 * An unpinned tab is a preview: the next file opened takes its place, so browsing does not pile up tabs.
 */
export type FileTab = { url: string; isPinned: boolean };

/**
 * `reveals` counts visits, so opening the place already open scrolls back to it.
 */
export type OpenFiles = {
  tabs: FileTab[];
  current: Place | undefined;
  back: Place[];
  forward: Place[];
  reveals: number;
};

const MAX_HISTORY = 50;

const MAX_RECENT_FILES = 5;

const hasUrl = hasShapeOf({ url: '' });

const isPlace = (value: unknown): value is Place =>
  hasUrl(value) && ['number', 'undefined'].includes(typeof Reflect.get(value, 'line'));

const isPlaceList = isListOf(isPlace);

const isTabList = isListOf(hasShapeOf<FileTab>({ url: '', isPinned: false }));

export function isOpenFiles(value: unknown): value is OpenFiles {
  if (!hasShapeOf({ reveals: 0 })(value)) return false;

  const current: unknown = Reflect.get(value, 'current');

  return (
    isTabList(Reflect.get(value, 'tabs')) &&
    isPlaceList(Reflect.get(value, 'back')) &&
    isPlaceList(Reflect.get(value, 'forward')) &&
    (current === undefined || isPlace(current))
  );
}

export const NO_OPEN_FILES: OpenFiles = { tabs: [], current: undefined, back: [], forward: [], reveals: 0 };

function withTab(tabs: readonly FileTab[], url: string): FileTab[] {
  if (tabs.some((tab) => tab.url === url)) return [...tabs];

  const previewIndex = tabs.findIndex((tab) => !tab.isPinned);
  const tab = { url, isPinned: false };

  return previewIndex < 0 ? [...tabs, tab] : tabs.with(previewIndex, tab);
}

const isSamePlace = (place: Place | undefined, other: Place): boolean =>
  place?.url === other.url && place.line === other.line;

/**
 * The files visited last, newest first, among those the page still loads.
 */
export function recentUrls(files: OpenFiles, isLoaded: (url: string) => boolean): string[] {
  const urls = [...files.back, ...files.forward.toReversed()].map((place) => place.url).toReversed();

  return [...new Set(urls)].filter(isLoaded).slice(0, MAX_RECENT_FILES);
}

/**
 * Opens a place and remembers the one left, for going back.
 */
export function visit(files: OpenFiles, place: Place): OpenFiles {
  if (isSamePlace(files.current, place)) return { ...files, reveals: files.reveals + 1 };

  return {
    reveals: files.reveals + 1,
    tabs: withTab(files.tabs, place.url),
    current: place,
    back: files.current === undefined ? files.back : [...files.back, files.current].slice(-MAX_HISTORY),
    forward: [],
  };
}

/**
 * Opens a place in a tab of its own, which no later visit replaces; the preview tab stays as it was.
 */
export const visitPinned = (files: OpenFiles, place: Place): OpenFiles => visit(pin(files, place.url), place);

/**
 * Goes to a definition from the place clicked, which back returns to. A definition in another file opens in a tab of
 * its own, so the file read before stays open.
 */
export function visitDefinition(files: OpenFiles, from: Place, definition: Place): OpenFiles {
  const opened = { ...files, current: from };

  return from.url === definition.url ? visit(opened, definition) : visitPinned(opened, definition);
}

/**
 * Opens a place without a history entry, for following the paused line through steps.
 */
export function follow(files: OpenFiles, place: Place): OpenFiles {
  return { ...files, tabs: withTab(files.tabs, place.url), current: place };
}

export function goBack(files: OpenFiles): OpenFiles {
  const place = files.back.at(-1);
  if (place === undefined) return files;

  return {
    reveals: files.reveals + 1,
    tabs: withTab(files.tabs, place.url),
    current: place,
    back: files.back.slice(0, -1),
    forward: files.current === undefined ? files.forward : [files.current, ...files.forward],
  };
}

export function goForward(files: OpenFiles): OpenFiles {
  const [place, ...forward] = files.forward;
  if (place === undefined) return files;

  return {
    reveals: files.reveals + 1,
    tabs: withTab(files.tabs, place.url),
    current: place,
    back: files.current === undefined ? files.back : [...files.back, files.current],
    forward,
  };
}

export function pin(files: OpenFiles, url: string): OpenFiles {
  const tabs = files.tabs.some((tab) => tab.url === url) ? files.tabs : [...files.tabs, { url, isPinned: true }];

  return { ...files, tabs: tabs.map((tab) => (tab.url === url ? { url, isPinned: true } : tab)) };
}

/**
 * Closing the shown file shows its right neighbor, or else its left one.
 */
export function close(files: OpenFiles, url: string): OpenFiles {
  const index = files.tabs.findIndex((tab) => tab.url === url);
  if (index < 0) return files;

  const tabs = files.tabs.toSpliced(index, 1);
  if (files.current?.url !== url) return { ...files, tabs };

  const neighbor = tabs[index] ?? tabs[index - 1];

  return { ...files, tabs, current: neighbor === undefined ? undefined : { url: neighbor.url, line: undefined } };
}

/**
 * Files with a line edited in the browser that differs from the line on disk.
 */
export const unsavedUrls = (lineEdits: ReadonlyMap<string, LineEdit>): ReadonlySet<string> =>
  new Set([...lineEdits.values()].flatMap((edit) => (hasChanges(edit) ? [edit.sourceUrl] : [])));
