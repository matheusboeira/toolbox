import { describe, expect, it } from 'vitest';
import { isFavoriteFile, matchingFavorites, toggleFavorite } from './favorites.ts';

const compose = { path: 'C:\\server\\docker-compose.yml', name: 'docker-compose.yml' };
const unit = { path: 'C:\\app\\Unit1.pas', name: 'Unit1.pas' };

describe('toggleFavorite', () => {
  it('adds a file at the end and removes it the second time', () => {
    const added = toggleFavorite([compose], unit);

    expect(added).toEqual([compose, unit]);
    expect(toggleFavorite(added, unit)).toEqual([compose]);
  });

  it('keeps only the path and name of what it is given', () => {
    expect(toggleFavorite([], { ...unit, size: 10 } as typeof unit)).toEqual([unit]);
  });
});

describe('matchingFavorites', () => {
  it('lists every favorite while nothing is typed and filters by name, ignoring case', () => {
    expect(matchingFavorites([compose, unit], '')).toEqual([compose, unit]);
    expect(matchingFavorites([compose, unit], 'UNIT')).toEqual([unit]);
  });
});

describe('isFavoriteFile', () => {
  it('accepts what was saved and refuses anything else', () => {
    expect(isFavoriteFile(unit)).toBe(true);
    expect(isFavoriteFile({ path: 'C:\\x' })).toBe(false);
  });
});
