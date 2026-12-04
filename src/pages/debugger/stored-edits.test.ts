import { describe, expect, it } from 'vitest';
import type { LineEdit } from './line-edit.ts';
import {
  builtScriptOf,
  parsedStoredEdits,
  partName,
  partTexts,
  storedBuiltScript,
  storedEdits,
} from './stored-edits.ts';

const edit = (scriptUrl: string): LineEdit => ({
  sourceUrl: `${scriptUrl}.ts`,
  scriptUrl,
  firstLine: 0,
  compiledLines: ['a()'],
  savedLines: ['a()'],
  text: 'b()',
  region: { startLine: 0, startColumn: 0, endLine: 0, endColumn: 3 },
});

const partOf = (url: string) => partName('http://localhost:4200', url);

describe('storedEdits', () => {
  const app = builtScriptOf({ text: 'a()\nc()', encodedMappings: 'AAAA', mapText: '{}' }, 'app.js.map');
  const built = new Map([['app.js', app]]);
  const lines = new Map([
    ['app.js.ts', ['a()']],
    ['other.js.ts', ['c()']],
  ]);

  it('keeps the edits of known scripts, with their parts apart, and survives the round trip', async () => {
    const stored = storedEdits([edit('app.js'), edit('other.js')], built, lines, partOf);
    const restored = parsedStoredEdits(JSON.stringify(stored));
    const parts = new Map(partTexts(partOf('app.js'), app));
    const script = restored?.scripts[0];

    expect(JSON.stringify(stored)).not.toContain('c()\n');
    expect(restored?.edits).toEqual([edit('app.js')]);
    expect(restored?.sourceLines).toEqual([['app.js.ts', ['a()']]]);
    expect(script && (await storedBuiltScript(script, async (name) => parts.get(name) ?? '')).lines).toEqual([
      'a()',
      'c()',
    ]);
    expect(script && (await storedBuiltScript(script, async (name) => parts.get(name) ?? ''))).toEqual(app);
  });

  it('keeps nothing when no edit is served, and ignores other versions', () => {
    expect(storedEdits([edit('other.js')], built, lines, partOf)).toBeUndefined();
    expect(parsedStoredEdits('{"version":1}')).toBeUndefined();
  });
});

describe('partName', () => {
  it('names each script of each origin apart, with letters and digits only', () => {
    const names = [partName('http://a', 'http://a/main.js'), partName('http://b', 'http://a/main.js')];

    expect(new Set(names).size).toBe(2);
    expect(names[0]).toMatch(/^[0-9a-f]+$/);
  });
});
