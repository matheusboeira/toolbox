import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { Parser } from 'web-tree-sitter';
import type { SyntaxToken } from './highlight.ts';
import { captureStyle, lineTokens } from './syntax-colors.ts';
import { createHighlighter } from './syntax-highlighter.ts';

const lightColor = (token: SyntaxToken | undefined) => token?.style?.['--syntax-light'];

const coloredWords = (line: SyntaxToken[] | undefined) =>
  (line ?? []).filter((token) => token.style !== undefined).map((token) => [token.content, lightColor(token)]);

describe('captureStyle', () => {
  it('colors a capture by its own name or else by its parent', () => {
    expect(captureStyle('keyword')?.['--syntax-light']).toBe('#cf222e');
    expect(captureStyle('function.method.call')?.['--syntax-dark']).toBe('#d2a8ff');
  });

  it('keeps the text color for punctuation and plain variables', () => {
    expect(captureStyle('punctuation.bracket')).toBeUndefined();
    expect(captureStyle('variable')).toBeUndefined();
  });
});

describe('lineTokens', () => {
  it('lets an inner capture paint over the outer one and cuts the text at line breaks', () => {
    const lines = lineTokens('"a\\n"\nx', [
      { name: 'string', startIndex: 0, endIndex: 5 },
      { name: 'string.escape', startIndex: 2, endIndex: 4 },
    ]);

    expect(lines.map((line) => line.map((token) => token.content))).toEqual([['"a', '\\n', '"'], ['x']]);
    expect(lightColor(lines[0]?.[1])).toBe('#0550ae');
  });

  it('keeps the first colored pattern on a node, skipping the ones without a color', () => {
    const [line] = lineTokens('Foo', [
      { name: 'variable', startIndex: 0, endIndex: 3 },
      { name: 'type', startIndex: 0, endIndex: 3 },
      { name: 'function', startIndex: 0, endIndex: 3 },
    ]);

    expect(lightColor(line?.[0])).toBe('#953800');
  });
});

describe('createHighlighter', () => {
  const grammars = new URL('./grammars/', import.meta.url);
  const colorLines = createHighlighter({
    initialize: () => Parser.init(),
    grammar: async (language) => readFileSync(new URL(`${language}.wasm`, grammars)),
    query: async (language) => readFileSync(new URL(`${language}.scm`, grammars), 'utf8'),
  });

  it('colors TypeScript, counting positions in UTF-16 like JavaScript strings', async () => {
    const lines = await colorLines("const ação = '✨';\nfunction run(): void {}", 'typescript');

    expect(coloredWords(lines[0])).toContainEqual(["'✨'", '#0a3069']);
    expect(coloredWords(lines[1])).toEqual(
      expect.arrayContaining([
        ['function', '#cf222e'],
        ['run', '#8250df'],
        ['void', '#953800'],
      ]),
    );
  });

  it('colors C#', async () => {
    const lines = await colorLines('public class Produto {\n  public string Nome() => "Olá";\n}', 'csharp');

    expect(coloredWords(lines[0])).toEqual(
      expect.arrayContaining([
        ['public', '#cf222e'],
        ['Produto', '#953800'],
      ]),
    );
    expect(coloredWords(lines[1])).toEqual(
      expect.arrayContaining([
        ['Nome', '#8250df'],
        ['"Olá"', '#0a3069'],
      ]),
    );
  });

  it('colors C++ with its own patterns and the C ones under them', async () => {
    const lines = await colorLines('class Motor {\n  virtual int ligar() { return 0; }\n};', 'cpp');

    expect(coloredWords(lines[0])).toContainEqual(['class', '#cf222e']);
    expect(coloredWords(lines[1])).toEqual(
      expect.arrayContaining([
        ['virtual', '#cf222e'],
        ['ligar', '#8250df'],
        ['return', '#cf222e'],
      ]),
    );
  });

  it('colors Delphi', async () => {
    const lines = await colorLines("procedure TForm1.Run;\nbegin\n  ShowMessage('Olá');\nend;", 'pascal');

    expect(coloredWords(lines[0])).toContainEqual(['procedure', '#cf222e']);
    expect(coloredWords(lines[2])).toContainEqual(["'Olá'", '#0a3069']);
  });
});
