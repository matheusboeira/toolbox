import { createHighlighterCore } from 'shiki/core';
import { createOnigurumaEngine } from 'shiki/engine/oniguruma';
import { type BundledLanguage, bundledLanguages } from 'shiki/langs';
import { bundledThemes } from 'shiki/themes';
import type { SyntaxStyle, SyntaxToken } from './highlight.ts';

const SYNTAX_THEMES = { light: 'github-light-default', dark: 'github-dark-default' } as const;

const highlighter = createHighlighterCore({
  themes: [bundledThemes[SYNTAX_THEMES.light](), bundledThemes[SYNTAX_THEMES.dark]()],
  langs: [],
  engine: createOnigurumaEngine(import('shiki/wasm')),
});

export async function colorTextMateLines(code: string, language: BundledLanguage): Promise<SyntaxToken[][]> {
  const loaded = await highlighter;
  await loaded.loadLanguage(bundledLanguages[language]);

  const { tokens } = loaded.codeToTokens(code, {
    lang: language,
    themes: SYNTAX_THEMES,
    defaultColor: false,
    cssVariablePrefix: '--syntax-',
  });

  const plain = loaded.getTheme(SYNTAX_THEMES.light).fg.toLowerCase();
  /**
   * The theme's own text color is left out, so plain text takes the app's, as in the files tree-sitter colors.
   */
  const styleOf = (style: SyntaxStyle | undefined) =>
    style?.['--syntax-light']?.toLowerCase() === plain ? undefined : style;

  return tokens.map((line) => line.map((token) => ({ content: token.content, style: styleOf(token.htmlStyle) })));
}
