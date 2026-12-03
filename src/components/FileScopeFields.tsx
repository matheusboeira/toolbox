import { cn } from 'cn';
import { X } from 'lucide-react';
import { SearchInput } from '@/components/SearchInput.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { type FileScope, globsOf, SCOPE_FIELDS } from '@/lib/file-scope.ts';

export type FileScopeChipProps = { scope: FileScope; onOpen: () => void; onClear: () => void };

export function FileScopeChip({ scope, onOpen, onClear }: FileScopeChipProps) {
  const { t } = useTranslation();
  const summary = SCOPE_FIELDS.filter((field) => globsOf(scope[field]).length > 0)
    .map((field) => t(`fileScope.chip.${field}`, { globs: globsOf(scope[field]).join(', ') }))
    .join(' · ');

  return (
    <div className="flex min-w-0 items-center gap-1 rounded-md bg-primary/10 pr-1 text-primary-ink text-xs">
      <button
        type="button"
        title={summary}
        onClick={onOpen}
        className="min-w-0 flex-1 truncate rounded-md px-2 py-1 text-left font-mono hover:bg-primary/20"
      >
        {summary}
      </button>
      <button
        type="button"
        aria-label={t('fileScope.clear')}
        title={t('fileScope.clear')}
        onClick={onClear}
        className="shrink-0 rounded p-0.5 hover:bg-primary/20"
      >
        <X aria-hidden className="size-3" />
      </button>
    </div>
  );
}

export type FileScopeFieldsProps = {
  scope: FileScope;
  onScopeChange: (scope: FileScope) => void;
  fieldClassName?: string;
  className?: string;
};

export function FileScopeFields({ scope, onScopeChange, fieldClassName, className }: FileScopeFieldsProps) {
  const { t } = useTranslation();

  return (
    <div className={cn('flex flex-col gap-2', className)}>
      {SCOPE_FIELDS.map((field) => (
        <div key={field} className="flex min-w-0 flex-col gap-1 px-0.5">
          <label htmlFor={`scope-${field}`} className="text-muted-foreground text-xs">
            {t(`fileScope.${field}`)}
          </label>
          <SearchInput
            id={`scope-${field}`}
            value={scope[field]}
            onValueChange={(text) => onScopeChange({ ...scope, [field]: text })}
            placeholder={t(`fileScope.${field}Placeholder`)}
            className={cn('font-mono', fieldClassName)}
          />
        </div>
      ))}
    </div>
  );
}
