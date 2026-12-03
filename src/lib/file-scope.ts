/**
 * Comma-separated globs, as VS Code takes them: `*.css, src/components`. Empty includes every file.
 */
export type FileScope = { include: string; exclude: string };

export const EVERY_FILE: FileScope = { include: '', exclude: '' };

export const SCOPE_FIELDS = ['include', 'exclude'] as const;

export const globsOf = (list: string): string[] =>
  list
    .split(',')
    .map((glob) => glob.trim())
    .filter((glob) => glob !== '');

export const isScoped = (scope: FileScope): boolean => SCOPE_FIELDS.some((field) => globsOf(scope[field]).length > 0);

/**
 * The folder search's single filter, where `!` in front of a glob excludes it.
 */
export function filterOf(scope: FileScope): string {
  const excluded = globsOf(scope.exclude).map((glob) => (glob.startsWith('!') ? glob : `!${glob}`));

  return [...globsOf(scope.include), ...excluded].join(', ');
}
