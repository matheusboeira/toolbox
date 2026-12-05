import { Parser } from 'web-tree-sitter';
import parserWasm from 'web-tree-sitter/web-tree-sitter.wasm?url';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { createHighlighter } from '@/lib/syntax-highlighter.ts';
import { type SyntaxLanguage, syntaxLanguage } from '@/lib/syntax-language.ts';
import { textMateLanguage } from '@/lib/textmate-language.ts';

/**
 * Shiki's TextMate grammars are much slower than tree-sitter, so a file only they cover is colored up to here.
 */
const MAX_TEXTMATE_LINES = 15_000;

const GRAMMAR_URLS = import.meta.glob<string>('../../lib/grammars/*.wasm', { query: '?url', import: 'default' });

const QUERIES = import.meta.glob<string>('../../lib/grammars/*.scm', { query: '?raw', import: 'default' });

function grammarFile<File>(files: Record<string, () => Promise<File>>, language: SyntaxLanguage, extension: string) {
  const file = files[`../../lib/grammars/${language}.${extension}`];
  if (file === undefined) throw new Error(`No ${extension} file for ${language}`);
  return file();
}

const colorLines = createHighlighter({
  initialize: () => Parser.init({ locateFile: () => parserWasm }),
  grammar: (language) => grammarFile(GRAMMAR_URLS, language, 'wasm'),
  query: (language) => grammarFile(QUERIES, language, 'scm'),
});

async function colorFile({ fileName, lines }: SyntaxRequest): Promise<SyntaxToken[][] | undefined> {
  const language = syntaxLanguage(fileName);
  if (language !== undefined) return colorLines(lines.join('\n'), language);

  const textMate = textMateLanguage(fileName);
  if (textMate === undefined) return undefined;

  const { colorTextMateLines } = await import('@/lib/textmate-highlighter.ts');
  return colorTextMateLines(lines.slice(0, MAX_TEXTMATE_LINES).join('\n'), textMate);
}

self.addEventListener('message', (event: MessageEvent<SyntaxRequest>) => {
  const { id } = event.data;

  colorFile(event.data)
    .then((lines) => self.postMessage({ id, lines } satisfies SyntaxResponse))
    .catch(() => self.postMessage({ id, lines: undefined } satisfies SyntaxResponse));
});

/**
 * `fileName` picks the grammar by its extension.
 */
export type SyntaxRequest = { id: string; fileName: string; lines: readonly string[] };

export type SyntaxResponse = { id: string; lines: SyntaxToken[][] | undefined };
