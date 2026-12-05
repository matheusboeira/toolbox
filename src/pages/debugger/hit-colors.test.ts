import { describe, expect, it } from 'vitest';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { cacheKey, type HitRequest, hitColors, hitKey, mergedCache, missingRequests } from './hit-colors.ts';

const request = (line: number, code: string): HitRequest => ({ key: hitKey('app.ts', line), fileName: 'app.ts', code });

const tokens = (content: string): SyntaxToken[] => [{ content, style: { '--syntax-light': '#cf222e' } }];

describe('hit colors', () => {
  const first = request(1, 'let a');
  const second = request(2, 'let b');
  const cache = new Map([[cacheKey(first), tokens('let a')]]);

  it('keeps the colors of the lines already found while more results arrive', () => {
    expect(hitColors([first, second], cache).get(first.key)).toEqual(tokens('let a'));
  });

  it('asks only for the new lines, and again for a line whose text changed', () => {
    expect(missingRequests([first, second], cache)).toEqual([second]);
    expect(missingRequests([request(1, 'let changed')], cache)).toHaveLength(1);
  });

  it('does not ask again for a line that has no colors', () => {
    expect(missingRequests([second], new Map([[cacheKey(second), undefined]]))).toEqual([]);
  });

  it('drops the lines no longer in the results when new colors arrive', () => {
    const merged = mergedCache(cache, new Map([[cacheKey(second), tokens('let b')]]), new Set([cacheKey(second)]));

    expect([...merged.keys()]).toEqual([cacheKey(second)]);
  });
});
