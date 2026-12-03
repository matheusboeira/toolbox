import { cn } from 'cn';
import { ExternalLink } from 'lucide-react';

export type OpenFileButtonProps = { label: string; isShown: boolean; onOpen: () => void };

/**
 * Sits over the right end of a row inside a `group`: shown while the row is hovered or `isShown`.
 */
export function OpenFileButton({ label, isShown, onOpen }: OpenFileButtonProps) {
  return (
    <button
      type="button"
      tabIndex={-1}
      aria-label={label}
      title={label}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onOpen}
      className={cn(
        'absolute top-1/2 right-2 grid size-7 -translate-y-1/2 place-items-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground',
        !isShown && 'opacity-0 focus-visible:opacity-100 group-hover:opacity-100',
      )}
    >
      <ExternalLink aria-hidden className="size-4" />
    </button>
  );
}
