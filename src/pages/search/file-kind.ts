export const FILE_KINDS = ['app', 'document', 'code', 'archive', 'media', 'other'] as const;

/**
 * The same lists as `file_kind.rs`, where an extension in two lists (a .bat is a program and a script) takes the
 * first kind here, plus archives and media, which the Rust side does not search by.
 */
const EXTENSIONS: Readonly<Record<Exclude<FileKind, 'other'>, readonly string[]>> = {
  app: ['exe', 'lnk', 'msi', 'bat', 'cmd', 'ps1', 'appref-ms', 'url'],
  document: ['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'odt', 'ods', 'rtf', 'txt', 'md', 'csv', 'epub'],
  code: [
    ...['ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'json', 'jsonc', 'css', 'scss', 'html', 'vue', 'svelte', 'rs', 'toml'],
    ...['go', 'py', 'rb', 'php', 'java', 'kt', 'kts', 'cs', 'fs', 'vb', 'c', 'h', 'cpp', 'hpp', 'cc', 'swift', 'dart'],
    ...['lua', 'sql', 'sh', 'psm1', 'yml', 'yaml', 'xml', 'ini', 'cfg', 'conf', 'env', 'gradle', 'pas', 'dpr', 'dpk'],
    ...['dfm', 'dproj', 'groupproj', 'inc', 'lpr', 'lfm', 'log', 'gitignore', 'nsh'],
  ],
  archive: ['zip', 'rar', '7z', 'tar', 'gz', 'tgz', 'bz2', 'xz', 'iso', 'cab'],
  media: [
    ...['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'svg', 'tif', 'tiff', 'heic'],
    ...['mp3', 'wav', 'flac', 'ogg', 'm4a', 'mp4', 'mkv', 'avi', 'mov', 'webm'],
  ],
};

/**
 * Reversed, so the first kind that lists an extension is the one the map keeps.
 */
const KIND_BY_EXTENSION: ReadonlyMap<string, FileKind> = new Map(
  FILE_KINDS.flatMap((kind) =>
    kind === 'other' ? [] : EXTENSIONS[kind].map((extension): [string, FileKind] => [extension, kind]),
  ).reverse(),
);

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.');

  return dot < 0 ? '' : name.slice(dot + 1).toLowerCase();
}

export const fileKindOf = (name: string): FileKind => KIND_BY_EXTENSION.get(extensionOf(name)) ?? 'other';

export type FileKind = (typeof FILE_KINDS)[number];
