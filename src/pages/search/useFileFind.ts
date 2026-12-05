import { useEffect, useState } from 'react';
import type { LineHit } from '@/api/search.ts';
import { useIsPageActive } from '@/components/page-activity.ts';
import { findInLines, rangesByLine } from './find-in-lines.ts';

export function useFileFind(lines: readonly string[] | undefined, hits: readonly LineHit[], line: number | undefined) {
  const [isOpen, setIsOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const [openings, setOpenings] = useState(0);
  const isAvailable = lines !== undefined;
  const isActive = useIsPageActive();
  const matches = isOpen && lines !== undefined ? findInLines(lines, query) : [];
  const current = matches.length === 0 ? undefined : Math.min(index, matches.length - 1);
  const isFinding = isOpen && query !== '';
  const currentMatch = current === undefined ? undefined : matches[current];
  const activeLine = isFinding ? currentMatch && currentMatch.line + 1 : line;

  const highlights = isFinding
    ? new Map([...rangesByLine(matches)].map(([index, ranges]) => [index + 1, ranges]))
    : new Map(hits.map((hit) => [hit.line, hit.ranges]));

  /**
   * `lineNumber` counts from 1, like `highlights`.
   */
  const currentRangeOf = (lineNumber: number) =>
    isFinding && currentMatch?.line === lineNumber - 1 ? ([currentMatch.start, currentMatch.end] as const) : undefined;

  useEffect(() => {
    if (!isActive) return;

    function openOnShortcut(event: KeyboardEvent) {
      if (!(event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === 'f')) return;

      event.preventDefault();
      if (!isAvailable) return;

      setIsOpen(true);
      setOpenings((current) => current + 1);
    }

    window.addEventListener('keydown', openOnShortcut);

    return () => window.removeEventListener('keydown', openOnShortcut);
  }, [isActive, isAvailable]);

  function changeQuery(next: string) {
    setQuery(next);
    setIndex(0);
  }

  function move(step: number) {
    if (matches.length === 0) return;

    setIndex(((current ?? 0) + step + matches.length) % matches.length);
  }

  return {
    isOpen,
    openings,
    activeLine,
    highlights,
    currentRangeOf,
    query,
    matches,
    current,
    changeQuery,
    next: () => move(1),
    previous: () => move(-1),
    close: () => setIsOpen(false),
  };
}
