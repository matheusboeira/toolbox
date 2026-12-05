import { cn } from 'cn';

const TILE_LETTERS = 2;

export function ProcessTile({ name, className }: { name: string; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'grid size-7 shrink-0 place-items-center rounded-md bg-muted font-mono font-semibold text-[10px] text-muted-foreground',
        className,
      )}
    >
      {name
        .replace(/\.exe$/i, '')
        .slice(0, TILE_LETTERS)
        .toUpperCase()}
    </span>
  );
}
