import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button.tsx';

export type ToolButtonProps = { label: string; isDisabled?: boolean; onClick: () => void; children: ReactNode };

export function ToolButton({ label, isDisabled = false, onClick, children }: ToolButtonProps) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      title={label}
      disabled={isDisabled}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}
