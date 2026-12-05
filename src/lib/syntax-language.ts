/**
 * The languages with a tree-sitter grammar in `grammars/`: `<language>.wasm` and its highlight query `<language>.scm`.
 */
export const SYNTAX_LANGUAGES = [
  'bash',
  'c',
  'csharp',
  'css',
  'go',
  'html',
  'java',
  'javascript',
  'json',
  'pascal',
  'powershell',
  'python',
  'rust',
  'toml',
  'tsx',
  'typescript',
  'xml',
  'yaml',
] as const;

export const EXTENSION_LANGUAGES: Readonly<Record<string, SyntaxLanguage>> = {
  sh: 'bash',
  bash: 'bash',
  c: 'c',
  h: 'c',
  cs: 'csharp',
  csx: 'csharp',
  css: 'css',
  go: 'go',
  html: 'html',
  htm: 'html',
  java: 'java',
  js: 'javascript',
  jsx: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  json: 'json',
  pas: 'pascal',
  dpr: 'pascal',
  dpk: 'pascal',
  inc: 'pascal',
  lpr: 'pascal',
  pp: 'pascal',
  ps1: 'powershell',
  psm1: 'powershell',
  psd1: 'powershell',
  py: 'python',
  rs: 'rust',
  toml: 'toml',
  tsx: 'tsx',
  ts: 'typescript',
  mts: 'typescript',
  cts: 'typescript',
  xml: 'xml',
  svg: 'xml',
  xsd: 'xml',
  dproj: 'xml',
  groupproj: 'xml',
  csproj: 'xml',
  yml: 'yaml',
  yaml: 'yaml',
};

export function syntaxLanguage(fileName: string): SyntaxLanguage | undefined {
  const extension = fileName.includes('.') ? (fileName.split('.').pop()?.toLowerCase() ?? '') : '';

  return EXTENSION_LANGUAGES[extension];
}

export type SyntaxLanguage = (typeof SYNTAX_LANGUAGES)[number];
