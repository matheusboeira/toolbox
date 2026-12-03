import { cn } from 'cn';
import { ChevronRight, Pencil } from 'lucide-react';
import { type KeyboardEvent, useEffect, useState } from 'react';
import { toast } from 'sonner';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { initialEditText, type VariableOwner } from './edit-value.ts';
import type { Variable } from './useDebugger.ts';

export type VariableActions = {
  loadChildren: (objectId: string) => Promise<Variable[]>;
  editValue: (owner: VariableOwner, name: string, text: string) => Promise<void>;
};

/**
 * `owner` is undefined for a scope the browser cannot change, whose variables are then read-only.
 */
export type VariableTreeProps = {
  variables: readonly Variable[];
  owner: VariableOwner | undefined;
  actions: VariableActions;
};

export function VariableTree({ variables, owner, actions }: VariableTreeProps) {
  return (
    <ul className="flex flex-col font-mono">
      {variables.map((variable) => (
        <VariableItem key={variable.name} variable={variable} owner={owner} actions={actions} />
      ))}
    </ul>
  );
}

type VariableItemProps = { variable: Variable; owner: VariableOwner | undefined; actions: VariableActions };

function VariableItem({ variable, owner, actions }: VariableItemProps) {
  const { t } = useTranslation();
  const [children, setChildren] = useState<Variable[]>();
  const [isOpen, setIsOpen] = useState(false);
  const [isEditing, setIsEditing] = useState(false);
  const { objectId } = variable;
  const { loadChildren } = actions;
  const editLabel = t('debugger.variables.edit', { name: variable.name });

  useEffect(() => {
    let isCurrent = true;
    if (!isOpen || objectId === undefined) return;

    loadChildren(objectId)
      .then((loaded) => {
        if (isCurrent) setChildren(loaded);
      })
      .catch((error: unknown) => toast.error(t('debugger.commandFailed'), { description: String(error) }));

    return () => {
      isCurrent = false;
    };
  }, [isOpen, objectId, loadChildren, t]);

  function submit(text: string) {
    if (owner === undefined) return;

    actions
      .editValue(owner, variable.name, text)
      .then(() => setIsEditing(false))
      .catch((error: unknown) =>
        toast.error(t('debugger.variables.editFailed'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  return (
    <li>
      <div className="group flex min-w-0 items-center gap-1 rounded px-1 py-0.5 hover:bg-accent">
        <button
          type="button"
          disabled={objectId === undefined}
          aria-expanded={objectId === undefined ? undefined : isOpen}
          onClick={() => setIsOpen(!isOpen)}
          className="flex shrink-0 items-center gap-1 disabled:cursor-default"
        >
          <ChevronRight
            aria-hidden
            className={cn(
              'size-3 shrink-0 transition-transform',
              isOpen && 'rotate-90',
              objectId === undefined && 'invisible',
            )}
          />
          <span className="text-primary-ink">{variable.name}</span>
        </button>
        {isEditing ? (
          <ValueEditor
            initialText={initialEditText(variable.value, objectId !== undefined)}
            label={editLabel}
            onSubmit={submit}
            onCancel={() => setIsEditing(false)}
          />
        ) : (
          <ValueText value={variable.value} onEdit={owner === undefined ? undefined : () => setIsEditing(true)} />
        )}
        {owner !== undefined && !isEditing && (
          <button
            type="button"
            aria-label={editLabel}
            title={editLabel}
            onClick={() => setIsEditing(true)}
            className="shrink-0 rounded p-0.5 text-muted-foreground opacity-0 hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
          >
            <Pencil aria-hidden className="size-3" />
          </button>
        )}
      </div>
      {isOpen && children !== undefined && objectId !== undefined && (
        <div className="ml-3 border-l pl-1">
          <VariableTree variables={children} owner={{ type: 'object', objectId }} actions={actions} />
        </div>
      )}
    </li>
  );
}

type ValueTextProps = { value: string; onEdit: (() => void) | undefined };

/**
 * A double click edits, as in the browser's own tools; the pencil beside it is the way in from the keyboard.
 */
function ValueText({ value, onEdit }: ValueTextProps) {
  if (onEdit === undefined) {
    return (
      <span className="min-w-0 flex-1 truncate" title={value}>
        {value}
      </span>
    );
  }

  return (
    <button
      type="button"
      tabIndex={-1}
      title={value}
      onDoubleClick={onEdit}
      className="min-w-0 flex-1 cursor-text truncate text-left"
    >
      {value}
    </button>
  );
}

type ValueEditorProps = {
  initialText: string;
  label: string;
  onSubmit: (text: string) => void;
  onCancel: () => void;
};

function ValueEditor({ initialText, label, onSubmit, onCancel }: ValueEditorProps) {
  const { t } = useTranslation();

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter') onSubmit(event.currentTarget.value);
    if (event.key === 'Escape') onCancel();
  }

  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: the field appears because the user just asked to edit this value.
      autoFocus
      defaultValue={initialText}
      aria-label={label}
      placeholder={t('debugger.variables.editPlaceholder')}
      spellCheck={false}
      onKeyDown={handleKey}
      onBlur={onCancel}
      className="min-w-0 flex-1 rounded border border-ring bg-background px-1 outline-none"
    />
  );
}
