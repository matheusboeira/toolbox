import { Parser } from 'web-tree-sitter';
import parserWasm from 'web-tree-sitter/web-tree-sitter.wasm?url';
import type { SyntaxToken } from '@/lib/highlight.ts';
import { createHighlighter } from '@/lib/syntax-highlighter.ts';
import type { SyntaxLanguage } from '@/lib/syntax-language.ts';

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

self.addEventListener('message', (event: MessageEvent<SyntaxRequest>) => {
  const { id, code, language } = event.data;

  colorLines(code, language)
    .then((lines) => self.postMessage({ id, lines } satisfies SyntaxResponse))
    .catch(() => self.postMessage({ id, lines: undefined } satisfies SyntaxResponse));
});

export type SyntaxRequest = { id: string; code: string; language: SyntaxLanguage };

export type SyntaxResponse = { id: string; lines: SyntaxToken[][] | undefined };
