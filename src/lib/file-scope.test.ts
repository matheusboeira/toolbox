import { describe, expect, it } from 'vitest';
import { EVERY_FILE, filterOf, isScoped } from './file-scope.ts';

describe('filterOf', () => {
  it('joins the included globs and the excluded ones with a ! in front', () => {
    expect(filterOf({ include: '*.ts, src/ ', exclude: '*.test.ts,, !*.min.js' })).toBe(
      '*.ts, src/, !*.test.ts, !*.min.js',
    );
  });

  it('is empty for every file', () => {
    expect(filterOf(EVERY_FILE)).toBe('');
  });
});

describe('isScoped', () => {
  it('ignores fields with only commas and spaces', () => {
    expect(isScoped({ include: ' , ', exclude: '' })).toBe(false);
    expect(isScoped({ include: '', exclude: '*.css' })).toBe(true);
  });
});
