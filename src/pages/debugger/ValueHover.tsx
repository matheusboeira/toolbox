import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover.tsx';
import type { HoveredValue } from './useValueHover.ts';
import { type VariableActions, VariableTree } from './VariableTree.tsx';

/**
 * Above the hovered line, so the code being read stays in view.
 */
const LINE_DISTANCE = 8;

export type ValueHoverProps = {
  shown: HoveredValue | undefined;
  actions: VariableActions | undefined;
  onKeep: () => void;
  onLeave: () => void;
  onClose: () => void;
};

export function ValueHover({ shown, actions, onKeep, onLeave, onClose }: ValueHoverProps) {
  if (shown === undefined || actions === undefined) return null;

  return (
    <Popover open onOpenChange={(isOpen) => isOpen || onClose()}>
      <PopoverAnchor className="fixed size-0" style={{ left: shown.x, top: shown.top }} />
      <PopoverContent
        side="top"
        align="start"
        sideOffset={LINE_DISTANCE}
        onOpenAutoFocus={(event) => event.preventDefault()}
        onPointerEnter={onKeep}
        onPointerLeave={onLeave}
        className="max-h-80 w-auto max-w-[32rem] overflow-auto p-1.5 text-xs"
      >
        <VariableTree variables={[shown.variable]} owner={undefined} actions={actions} />
      </PopoverContent>
    </Popover>
  );
}
