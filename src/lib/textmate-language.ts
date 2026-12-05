import { type BundledLanguage, bundledLanguages } from 'shiki/langs';
import { extensionOf } from './syntax-language.ts';

const EXTENSION_LANGUAGES: Readonly<Record<string, BundledLanguage>> = {
  cfg: 'ini',
  conf: 'ini',
  env: 'dotenv',
  gradle: 'groovy',
  nsh: 'nsis',
};

const isBundledLanguage = (value: string): value is BundledLanguage => Object.hasOwn(bundledLanguages, value);

/**
 * The TextMate grammar Shiki has for a file, used only for the files no tree-sitter grammar covers.
 */
export function textMateLanguage(fileName: string): BundledLanguage | undefined {
  const extension = extensionOf(fileName);

  return EXTENSION_LANGUAGES[extension] ?? (isBundledLanguage(extension) ? extension : undefined);
}
