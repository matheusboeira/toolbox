import { describe, expect, it } from 'vitest';
import type { LineEdit } from './line-edit.ts';
import { base64Of } from './script-overrides.ts';
import { mapWithMappings, servedScript } from './served-script.ts';
import { decodeMappings, encodeMappings, type Mapping } from './source-map.ts';

const edit = (startLine: number, endLine: number, endColumn: number, text: string): LineEdit => ({
  sourceUrl: 'app.ts',
  scriptUrl: 'app.js',
  firstLine: startLine,
  compiledLines: Array<string>(endLine - startLine + 1).fill(''),
  savedLines: [],
  text,
  region: { startLine, startColumn: 2, endLine, endColumn },
});

const at = (generatedLine: number, generatedColumn: number, originalLine: number, originalColumn = 0): Mapping => ({
  generatedLine,
  generatedColumn,
  sourceIndex: 0,
  originalLine,
  originalColumn,
});

describe('servedScript', () => {
  const built = ['run(() => {', '  a();', '  b();', '});'];
  const mappings = [at(0, 0, 0), at(1, 2, 1, 2), at(2, 2, 2, 2), at(3, 0, 3)];

  it('puts an edit in place and keeps the semicolon the compiler added', () => {
    expect(servedScript(built, mappings, [edit(1, 1, 6, 'c()')]).text).toBe(
      ['run(() => {', '  c();', '  b();', '});'].join('\n'),
    );
  });

  it('keeps the line count of a shorter edit', () => {
    expect(servedScript(built, mappings, [edit(1, 2, 6, 'c()')]).text).toBe(
      ['run(() => {', '  c();', '', '});'].join('\n'),
    );
  });

  it('maps every added line to the edited line, and moves the code below', () => {
    const longer = servedScript(built, mappings, [edit(1, 1, 6, 'if (x) {\n    c()\n  }')]);

    expect(longer.text.split('\n')).toHaveLength(6);
    expect(decodeMappings(longer.mappings)).toEqual([
      at(0, 0, 0),
      at(1, 2, 1, 0),
      at(2, 4, 1, 4),
      at(3, 2, 1, 2),
      at(4, 2, 2, 2),
      at(5, 0, 3),
    ]);
  });

  it('rewrites an inline source map', () => {
    const map = base64Of(JSON.stringify({ mappings: encodeMappings(mappings) }));
    const served = servedScript([...built, `//# sourceMappingURL=data:application/json;base64,${map}`], mappings, [
      edit(1, 1, 6, 'c()\nd()'),
    ]);
    const servedMap = served.text.match(/base64,(\S+)/)?.[1] ?? '';

    expect(JSON.parse(atob(servedMap))).toEqual({ mappings: served.mappings });
  });
});

describe('mapWithMappings', () => {
  it('swaps the mappings key only, never text inside a source', () => {
    const map = JSON.stringify({ sourcesContent: ['const x = {"mappings": "no"}'], mappings: 'AAAA', names: [] });

    expect(JSON.parse(mapWithMappings(map, 'CCCC'))).toEqual({
      sourcesContent: ['const x = {"mappings": "no"}'],
      mappings: 'CCCC',
      names: [],
    });
  });
});
