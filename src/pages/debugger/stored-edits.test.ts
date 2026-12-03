import { describe, expect, it } from 'vitest';
import type { LineEdit } from './line-edit.ts';
import { builtScriptOf, parsedStoredEdits, storedEdits } from './stored-edits.ts';

const edit = (scriptUrl: string): LineEdit => ({
  sourceUrl: `${scriptUrl}.ts`,
  scriptUrl,
  firstLine: 0,
  compiledLines: ['a()'],
  savedLines: ['a()'],
  text: 'b()',
  region: { startLine: 0, startColumn: 0, endLine: 0, endColumn: 3 },
});

describe('storedEdits', () => {
  const built = new Map([['app.js', { text: 'a()', mappings: [], mapUrl: 'app.js.map', mapText: '{}' }]]);
  const lines = new Map([
    ['app.js.ts', ['a()']],
    ['other.js.ts', ['c()']],
  ]);

  it('keeps the edits of known scripts and survives the round trip', () => {
    const stored = storedEdits([edit('app.js'), edit('other.js')], built, lines);
    const restored = parsedStoredEdits(JSON.stringify(stored));

    expect(restored?.edits).toEqual([edit('app.js')]);
    expect(restored?.sourceLines).toEqual([['app.js.ts', ['a()']]]);
    expect(restored?.scripts.map(builtScriptOf)).toEqual([...built.values()]);
  });

  it('keeps nothing when no edit is served, and ignores other versions', () => {
    expect(storedEdits([edit('other.js')], built, lines)).toBeUndefined();
    expect(parsedStoredEdits('{"version":0}')).toBeUndefined();
  });
});
