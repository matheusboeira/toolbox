import { describe, expect, it } from 'vitest';
import { generatedSpan, isVerbatim, replaceSpan, spanText, unsavedChanges } from './line-edit.ts';
import type { Mapping } from './source-map.ts';

const at = (generatedLine: number, generatedColumn: number, originalLine: number): Mapping => ({
  generatedLine,
  generatedColumn,
  sourceIndex: 0,
  originalLine,
  originalColumn: 0,
});

const generated = ['function save(user) {', '  if (user.isAdmin) { audit(); }', '}'].join('\n');

describe('generatedSpan', () => {
  const lines = generated.split('\n');

  it('spans from the line first mapping to the next line code, or the line end', () => {
    const mappings = [at(0, 0, 4), at(1, 2, 5), at(1, 6, 5), at(1, 22, 6), at(2, 0, 7)];

    expect(generatedSpan(mappings, 0, 5, lines)).toEqual({ line: 1, start: 2, end: 22 });
    expect(generatedSpan(mappings, 0, 6, lines)).toEqual({ line: 1, start: 22, end: lines[1]?.length });
  });

  it('ignores the mapping Vite adds at the start of the next generated line', () => {
    const mappings = [at(1, 2, 5), at(1, 6, 5), at(2, 0, 5), at(2, 0, 6)];

    expect(generatedSpan(mappings, 0, 5, lines)).toEqual({ line: 1, start: 2, end: lines[1]?.length });
  });

  it('refuses a line spread over generated lines or mixed with others', () => {
    expect(generatedSpan([at(0, 0, 5), at(1, 2, 5)], 0, 5, lines)).toBeUndefined();
    expect(generatedSpan([at(1, 2, 5), at(1, 6, 6), at(1, 9, 5)], 0, 5, lines)).toBeUndefined();
    expect(generatedSpan([at(1, 2, 5)], 0, 9, lines)).toBeUndefined();
  });
});

describe('isVerbatim', () => {
  it('ignores spacing and the semicolon the compiler adds', () => {
    expect(isVerbatim('    if (user.isAdmin) {', 'if (user.isAdmin)  {')).toBe(true);
    expect(isVerbatim('  this.save()', 'this.save();')).toBe(true);
  });

  it('refuses code the compiler changed', () => {
    expect(isVerbatim('const total = sum(items);', 'var total = sum(items);')).toBe(false);
    expect(isVerbatim('get(url)', '_http__WEBPACK_IMPORTED_MODULE_0__.get(url)')).toBe(false);
  });
});

describe('replaceSpan', () => {
  const span = { line: 1, start: 2, end: 20 };

  it('swaps the span and reports where the new code ends', () => {
    expect(spanText(generated, span)).toBe('if (user.isAdmin) ');

    const replaced = replaceSpan(generated, span, '  if (!user.isAdmin) ');

    expect(replaced.generated.split('\n')[1]).toBe('  if (!user.isAdmin) { audit(); }');
    expect(replaced.span).toEqual({ line: 1, start: 2, end: 21 });
  });

  it('keeps the semicolon the compiler added', () => {
    const code = 'a();\nthis.save();';

    expect(replaceSpan(code, { line: 1, start: 0, end: 12 }, 'this.load()').generated).toBe('a();\nthis.load();');
  });
});

describe('unsavedChanges', () => {
  const source = { url: 'app.ts', scriptId: '1', sourceIndex: 0, lines: ['if (!a) {', 'b()', 'c()'] };
  const edit = (line: number, savedText: string, sourceUrl = 'app.ts') => ({
    sourceUrl,
    line,
    scriptUrl: 'app.js',
    span: { line: 0, start: 0, end: 1 },
    compiledText: savedText,
    savedText,
    text: savedText,
  });

  it('lists the lines of this file that differ from the disk', () => {
    expect(unsavedChanges([edit(0, 'if (a) {'), edit(1, 'b()'), edit(2, 'd()', 'other.ts')], source)).toEqual([
      { line: 0, expected: 'if (a) {', text: 'if (!a) {' },
    ]);
  });
});
