import { describe, expect, it } from 'vitest';
import {
  decodeMappings,
  encodeMappings,
  generatedPosition,
  inlineSourceMap,
  originalPosition,
  parseSourceMap,
  resolveSource,
} from './source-map.ts';

/**
 * Line 0: column 0 maps to source 0 at 0:0, column 4 to 1:2. Line 1 is empty. Line 2: column 2 maps to 3:0.
 */
const MAPPINGS = 'AAAA,IACE;;EAEF';

describe('decodeMappings', () => {
  it('turns relative VLQ segments into absolute positions', () => {
    expect(decodeMappings(MAPPINGS)).toEqual([
      { generatedLine: 0, generatedColumn: 0, sourceIndex: 0, originalLine: 0, originalColumn: 0 },
      { generatedLine: 0, generatedColumn: 4, sourceIndex: 0, originalLine: 1, originalColumn: 2 },
      { generatedLine: 2, generatedColumn: 2, sourceIndex: 0, originalLine: 3, originalColumn: 0 },
    ]);
  });

  it('reads negative and multi-digit values', () => {
    expect(decodeMappings('gBAAgB,CAAD')).toEqual([
      { generatedLine: 0, generatedColumn: 16, sourceIndex: 0, originalLine: 0, originalColumn: 16 },
      { generatedLine: 0, generatedColumn: 17, sourceIndex: 0, originalLine: 0, originalColumn: 15 },
    ]);
  });
});

describe('encodeMappings', () => {
  it('encodes what it decodes, negative steps included', () => {
    const mappings = decodeMappings('AAAA,IAAI;;AAChBA,KAAK;gBAAgB,CAAD');

    expect(decodeMappings(encodeMappings(mappings))).toEqual(mappings);
  });
});

describe('positions', () => {
  const mappings = decodeMappings(MAPPINGS);

  it('finds the original line of a generated position', () => {
    expect(originalPosition(mappings, { line: 0, column: 6 })?.originalLine).toBe(1);
    expect(originalPosition(mappings, { line: 2, column: 0 })?.originalLine).toBe(3);
    expect(originalPosition(mappings, { line: 1, column: 0 })).toBeUndefined();
  });

  it('puts a breakpoint on the line itself or the next line with code', () => {
    expect(generatedPosition(mappings, 0, 1)).toMatchObject({ generatedLine: 0, generatedColumn: 4 });
    expect(generatedPosition(mappings, 0, 2)).toMatchObject({ generatedLine: 2, originalLine: 3 });
    expect(generatedPosition(mappings, 0, 4)).toBeUndefined();
  });
});

describe('source map files', () => {
  it('decodes an inline UTF-8 map', () => {
    const json = '{"sources":["ação.ts"],"mappings":""}';
    const base64 = btoa(String.fromCharCode(...new TextEncoder().encode(json)));

    expect(inlineSourceMap(`data:application/json;charset=utf-8;base64,${base64}`)).toBe(json);
    expect(inlineSourceMap('Login.tsx.map')).toBeUndefined();
  });

  it('accepts only objects shaped like a map', () => {
    expect(parseSourceMap('{"sources":[],"mappings":""}')).toEqual({ sources: [], mappings: '' });
    expect(parseSourceMap('[]')).toBeUndefined();
  });

  it('resolves sources against the script', () => {
    expect(resolveSource('Login.tsx', undefined, 'http://localhost:9090/src/pages/Login.tsx?t=1')).toBe(
      'http://localhost:9090/src/pages/Login.tsx',
    );
    expect(resolveSource('/src/App.tsx', '', 'http://localhost:9090/src/App.tsx')).toBe(
      'http://localhost:9090/src/App.tsx',
    );
    expect(resolveSource('App.tsx', '/src', 'http://localhost:9090/main.js')).toBe('http://localhost:9090/src/App.tsx');
  });
});
