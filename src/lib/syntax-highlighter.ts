import { Language, Parser, Query } from 'web-tree-sitter';
import type { SyntaxToken } from './highlight.ts';
import { lineTokens } from './syntax-colors.ts';
import type { SyntaxLanguage } from './syntax-language.ts';

/**
 * Colors code with tree-sitter. Each grammar loads once, on its first use: where its files come from differs between
 * the worker (URLs Vite serves) and the tests (the files on disk).
 */
export function createHighlighter({ initialize, grammar, query }: GrammarSource) {
  const parser = initialize().then(() => new Parser());
  const grammars = new Map<SyntaxLanguage, Promise<LoadedGrammar>>();

  async function load(language: SyntaxLanguage): Promise<LoadedGrammar> {
    const [loaded, source] = await Promise.all([
      parser.then(() => grammar(language)).then(Language.load),
      query(language),
    ]);

    return { language: loaded, query: new Query(loaded, source) };
  }

  return async function colorLines(code: string, language: SyntaxLanguage): Promise<SyntaxToken[][]> {
    const loading = grammars.get(language) ?? load(language);
    grammars.set(language, loading);

    const [ready, loaded] = await Promise.all([parser, loading]);
    ready.setLanguage(loaded.language);
    const tree = ready.parse(code);
    if (tree === null) return [];

    try {
      const captures = loaded.query.captures(tree.rootNode);
      return lineTokens(
        code,
        captures.map(({ name, node }) => ({ name, startIndex: node.startIndex, endIndex: node.endIndex })),
      );
    } finally {
      tree.delete();
    }
  };
}

export type GrammarSource = {
  initialize: () => Promise<void>;
  grammar: (language: SyntaxLanguage) => Promise<string | Uint8Array>;
  query: (language: SyntaxLanguage) => Promise<string>;
};

type LoadedGrammar = { language: Language; query: Query };
