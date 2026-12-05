import { cn } from 'cn';
import { extensionOf, type FileKind, fileKindOf } from './file-kind.ts';

export const KIND_TONES: Readonly<Record<FileKind, string>> = {
  app: 'bg-kind-app/20 text-kind-app',
  document: 'bg-kind-document/20 text-kind-document',
  code: 'bg-kind-code/20 text-kind-code',
  archive: 'bg-kind-archive/20 text-kind-archive',
  media: 'bg-kind-media/20 text-kind-media',
  other: 'bg-muted text-muted-foreground',
};

const MAX_BADGE_LETTERS = 4;

export type FileBadgeProps = {
  name: string;
  className?: string;
};

export function FileBadge({ name, className }: FileBadgeProps) {
  const extension = extensionOf(name);

  return (
    <span
      aria-hidden
      className={cn(
        'grid size-7 shrink-0 place-items-center rounded-md font-mono font-semibold text-[0.625rem] uppercase',
        KIND_TONES[fileKindOf(name)],
        className,
      )}
    >
      {extension.slice(0, MAX_BADGE_LETTERS) || 'file'}
    </span>
  );
}
