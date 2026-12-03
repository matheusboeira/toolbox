import { Check, X } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@/components/ui/button.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';

const TOOLTIP_GAP = 8;

export function HeaderTip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{children}</span>
      </TooltipTrigger>
      <TooltipContent side="bottom" sideOffset={TOOLTIP_GAP}>
        {label}
      </TooltipContent>
    </Tooltip>
  );
}

export type ConfirmActionProps = {
  label: string;
  confirmLabel: string;
  cancelLabel: string;
  icon: ReactNode;
  isDisabled?: boolean;
  onConfirm: () => void;
};

/**
 * An action that cannot be undone asks once more in place: check runs it, X keeps things as they are.
 */
export function ConfirmAction({ label, confirmLabel, cancelLabel, icon, isDisabled, onConfirm }: ConfirmActionProps) {
  const [isConfirming, setIsConfirming] = useState(false);

  if (isConfirming && isDisabled) setIsConfirming(false);

  if (!isConfirming) {
    return (
      <HeaderTip label={label}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={label}
          disabled={isDisabled}
          onClick={() => setIsConfirming(true)}
        >
          {icon}
        </Button>
      </HeaderTip>
    );
  }

  return (
    <>
      <HeaderTip label={confirmLabel}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={confirmLabel}
          onClick={() => {
            setIsConfirming(false);
            onConfirm();
          }}
          className="text-destructive hover:bg-destructive/10 hover:text-destructive"
        >
          <Check aria-hidden className="size-3.5" />
        </Button>
      </HeaderTip>
      <HeaderTip label={cancelLabel}>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={cancelLabel}
          onClick={() => setIsConfirming(false)}
        >
          <X aria-hidden className="size-3.5" />
        </Button>
      </HeaderTip>
    </>
  );
}
