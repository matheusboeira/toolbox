import { cn } from 'cn';
import { ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { Variable } from './useDebugger.ts';

export type VariableTreeProps = {
  variables: readonly Variable[];
  loadChildren: (objectId: string) => Promise<Variable[]>;
};

export function VariableTree({ variables, loadChildren }: VariableTreeProps) {
  return (
    <ul className="flex flex-col font-mono">
      {variables.map((variable) => (
        <VariableItem key={variable.name} variable={variable} loadChildren={loadChildren} />
      ))}
    </ul>
  );
}

type VariableItemProps = { variable: Variable; loadChildren: (objectId: string) => Promise<Variable[]> };

function VariableItem({ variable, loadChildren }: VariableItemProps) {
  const { t } = useTranslation();
  const [children, setChildren] = useState<Variable[]>();
  const [isOpen, setIsOpen] = useState(false);
  const { objectId } = variable;

  const content = (
    <>
      <ChevronRight
        aria-hidden
        className={cn(
          'size-3 shrink-0 transition-transform',
          isOpen && 'rotate-90',
          objectId === undefined && 'invisible',
        )}
      />
      <span className="shrink-0 text-primary">{variable.name}</span>
      <span className="truncate" title={variable.value}>
        {variable.value}
      </span>
    </>
  );

  if (objectId === undefined) {
    return (
      <li className="flex min-w-0 items-center gap-1 px-1 py-0.5" title={variable.value}>
        {content}
      </li>
    );
  }

  function toggle() {
    if (objectId === undefined) return;

    setIsOpen(!isOpen);
    if (children !== undefined) return;

    loadChildren(objectId)
      .then(setChildren)
      .catch((error: unknown) => toast.error(t('debugger.commandFailed'), { description: String(error) }));
  }

  return (
    <li>
      <button
        type="button"
        aria-expanded={isOpen}
        onClick={toggle}
        className="flex w-full min-w-0 items-center gap-1 rounded px-1 py-0.5 text-left hover:bg-accent"
      >
        {content}
      </button>
      {isOpen && children !== undefined && (
        <div className="ml-3 border-l pl-1">
          <VariableTree variables={children} loadChildren={loadChildren} />
        </div>
      )}
    </li>
  );
}
