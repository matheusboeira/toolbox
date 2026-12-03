import { cn } from 'cn';

const BADGE_TONES = {
  app: 'bg-primary/10 text-primary-ink',
  document: 'bg-destructive/10 text-destructive',
  code: 'bg-success/10 text-success',
  other: 'bg-muted text-muted-foreground',
} as const;

const TONE_BY_EXTENSION: Readonly<Record<string, keyof typeof BADGE_TONES>> = {
  exe: 'app',
  lnk: 'app',
  msi: 'app',
  bat: 'app',
  pdf: 'document',
  doc: 'document',
  docx: 'document',
  xls: 'document',
  xlsx: 'document',
  ppt: 'document',
  pptx: 'document',
  ts: 'code',
  tsx: 'code',
  js: 'code',
  jsx: 'code',
  rs: 'code',
  pas: 'code',
  dpr: 'code',
  dfm: 'code',
  py: 'code',
  cs: 'code',
  go: 'code',
  json: 'code',
  css: 'code',
  html: 'code',
  sql: 'code',
};

export type FileBadgeProps = {
  name: string;
  className?: string;
};

export function FileBadge({ name, className }: FileBadgeProps) {
  const extension = name.includes('.') ? (name.split('.').pop()?.toLowerCase() ?? '') : '';
  const tone = TONE_BY_EXTENSION[extension] ?? 'other';

  return (
    <span
      aria-hidden
      className={cn(
        'grid size-7 shrink-0 place-items-center rounded-md font-medium font-mono text-[0.625rem] uppercase',
        BADGE_TONES[tone],
        className,
      )}
    >
      {extension.slice(0, 4) || 'file'}
    </span>
  );
}
