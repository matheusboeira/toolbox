import { type BundledLanguage, bundledLanguages } from 'shiki/langs';

export const EXTENSION_LANGUAGES: Readonly<Record<string, BundledLanguage>> = {
  h: 'c',
  hpp: 'cpp',
  cc: 'cpp',
  psm1: 'powershell',
  cfg: 'ini',
  conf: 'ini',
  env: 'dotenv',
  gradle: 'groovy',
  pas: 'pascal',
  dpr: 'pascal',
  dpk: 'pascal',
  inc: 'pascal',
  lpr: 'pascal',
  dproj: 'xml',
  groupproj: 'xml',
  nsh: 'nsis',
};

const isBundledLanguage = (value: string): value is BundledLanguage => Object.hasOwn(bundledLanguages, value);

export function syntaxLanguage(fileName: string): BundledLanguage | undefined {
  const extension = fileName.includes('.') ? (fileName.split('.').pop()?.toLowerCase() ?? '') : '';

  return EXTENSION_LANGUAGES[extension] ?? (isBundledLanguage(extension) ? extension : undefined);
}
