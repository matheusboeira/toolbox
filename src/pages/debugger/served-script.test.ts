import { describe, expect, it } from 'vitest';
import type { LineEdit } from './line-edit.ts';
import { base64Of } from './script-overrides.ts';
import { servedScript, withInsertedLines } from './served-script.ts';

const edit = (startLine: number, endLine: number, endColumn: number, text: string): LineEdit => ({
  sourceUrl: 'app.ts',
  scriptUrl: 'app.js',
  firstLine: startLine,
  compiledLines: [],
  savedLines: [],
  text,
  region: { startLine, startColumn: 2, endLine, endColumn },
});

describe('servedScript', () => {
  const built = ['run(() => {', '  a();', '  b();', '});'].join('\n');

  it('puts an edit in place and keeps the semicolon the compiler added', () => {
    expect(servedScript(built, [edit(1, 1, 6, 'c()')]).text).toBe(
      ['run(() => {', '  c();', '  b();', '});'].join('\n'),
    );
  });

  it('keeps the line count of a shorter edit and reports the lines a longer one adds', () => {
    expect(servedScript(built, [edit(1, 2, 6, 'c()')]).text).toBe(['run(() => {', '  c();', '', '});'].join('\n'));

    const longer = servedScript(built, [edit(1, 1, 6, 'if (x) {\n    c()\n  }')]);
    expect(longer.text.split('\n')).toHaveLength(6);
    expect(longer.insertions).toEqual([{ afterLine: 1, count: 2 }]);
  });

  it('moves an inline source map along', () => {
    const map = base64Of(JSON.stringify({ mappings: 'AAAA;AACA;AACA' }));
    const served = servedScript(`${built}\n//# sourceMappingURL=data:application/json;base64,${map}`, [
      edit(1, 1, 6, 'c()\nd()'),
    ]);
    const servedMap = served.text.match(/base64,(\S+)/)?.[1] ?? '';

    expect(JSON.parse(atob(servedMap))).toEqual({ mappings: 'AAAA;AACA;;AACA' });
  });
});

describe('withInsertedLines', () => {
  it('adds empty generated lines below each edit, bottom first', () => {
    expect(
      withInsertedLines('A;B;C', [
        { afterLine: 0, count: 1 },
        { afterLine: 1, count: 2 },
      ]),
    ).toBe('A;;B;;;C');
  });
});
