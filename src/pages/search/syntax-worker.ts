import { createHighlighterCore } from 'shiki/core';
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript';
import { type BundledLanguage, bundledLanguages } from 'shiki/langs';
import { bundledThemes } from 'shiki/themes';
import type { SyntaxToken } from '@/lib/highlight.ts';

const SYNTAX_THEMES = { light: 'github-light-default', dark: 'github-dark-default' } as const;

const highlighter = createHighlighterCore({
  themes: [bundledThemes[SYNTAX_THEMES.light](), bundledThemes[SYNTAX_THEMES.dark]()],
  langs: [],
  engine: createJavaScriptRegexEngine({ forgiving: true }),
});

async function colorLines({ code, language }: SyntaxRequest): Promise<SyntaxToken[][]> {
  const loaded = await highlighter;

  await loaded.loadLanguage(bundledLanguages[language]);

  const { tokens } = loaded.codeToTokens(code, { lang: language, themes: SYNTAX_THEMES, defaultColor: false });

  return tokens.map((line) => line.map((token) => ({ content: token.content, style: token.htmlStyle })));
}

self.addEventListener('message', (event: MessageEvent<SyntaxRequest>) => {
  const { id } = event.data;

  colorLines(event.data)
    .then((lines) => self.postMessage({ id, lines } satisfies SyntaxResponse))
    .catch(() => self.postMessage({ id, lines: undefined } satisfies SyntaxResponse));
});

export type SyntaxRequest = { id: string; code: string; language: BundledLanguage };

export type SyntaxResponse = { id: string; lines: SyntaxToken[][] | undefined };
