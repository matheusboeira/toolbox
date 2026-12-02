import { cn } from 'cn';
import { Folder, Plus, Search, X } from 'lucide-react';
import { Fragment, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { type ContentOptions, SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { Button } from '@/components/ui/button.tsx';
import { Input } from '@/components/ui/input.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { MODE_ICONS } from './mode-icons.ts';
import type { SearchRoot } from './useSearchRoots.ts';

const MODE_GROUPS = [
  { group: 'byName', modes: ['all', 'apps', 'documents'] },
  { group: 'byContent', modes: ['content'] },
] as const satisfies readonly { group: string; modes: readonly SearchMode[] }[];

const OPTION_TOGGLES = [
  { option: 'isCaseSensitive', label: 'Aa' },
  { option: 'isWholeWord', label: 'ab' },
  { option: 'isRegex', label: '.*' },
] as const;

export type SearchBarProps = {
  inputRef: RefObject<HTMLInputElement | null>;
  text: string;
  mode: SearchMode;
  options: ContentOptions;
  roots: SearchRoot[];
  onTextChange: (text: string) => void;
  onModeChange: (mode: SearchMode) => void;
  onOptionsChange: (options: ContentOptions) => void;
  onRootToggle: (path: string) => void;
  onRootRemove: (path: string) => void;
  onRootAdd: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  onInputClick: () => void;
  onInputBlur: () => void;
  suggestions: ReactNode;
};

export function SearchBar({
  inputRef,
  text,
  mode,
  options,
  roots,
  onTextChange,
  onModeChange,
  onOptionsChange,
  onRootToggle,
  onRootRemove,
  onRootAdd,
  onKeyDown,
  onInputClick,
  onInputBlur,
  suggestions,
}: SearchBarProps) {
  const { t } = useTranslation();
  const isContent = mode === 'content';

  function changeMode(value: string) {
    const picked = SEARCH_MODES.find((option) => option === value);

    if (picked !== undefined) onModeChange(picked);
  }

  return (
    <section aria-label={t('search.region')} className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <div className="relative min-w-0 flex-1">
          <Search aria-hidden className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            ref={inputRef}
            type="search"
            value={text}
            onChange={(event) => onTextChange(event.target.value)}
            onKeyDown={onKeyDown}
            onClick={onInputClick}
            onBlur={onInputBlur}
            autoComplete="off"
            spellCheck={false}
            placeholder={t(isContent ? 'search.placeholder.content' : 'search.placeholder.names')}
            aria-label={t('search.input')}
            className="pr-16 pl-8"
          />
          <Kbd className="absolute top-1/2 right-2 -translate-y-1/2">Ctrl K</Kbd>
          {suggestions}
        </div>
        <Select value={mode} onValueChange={changeMode}>
          <SelectTrigger aria-label={t('search.modes.label')} className="w-56 shrink-0">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {MODE_GROUPS.map(({ group, modes }, index) => (
              <Fragment key={group}>
                {index > 0 && <SelectSeparator />}
                <SelectGroup>
                  <SelectLabel>{t(`search.modes.${group}`)}</SelectLabel>
                  {modes.map((option) => {
                    const Icon = MODE_ICONS[option];

                    return (
                      <SelectItem key={option} value={option}>
                        <Icon aria-hidden />
                        {t(`search.modes.${option}`)}
                      </SelectItem>
                    );
                  })}
                </SelectGroup>
              </Fragment>
            ))}
          </SelectContent>
        </Select>
        <fieldset aria-label={t('search.options.label')} className="flex gap-1">
          {OPTION_TOGGLES.map(({ option, label }) => (
            <Toggle
              key={option}
              variant="outline"
              title={t(`search.options.${option}`)}
              aria-label={t(`search.options.${option}`)}
              disabled={!isContent}
              pressed={options[option]}
              onPressedChange={(isPressed) => onOptionsChange({ ...options, [option]: isPressed })}
              className="font-mono text-xs data-[state=on]:border-primary/40 data-[state=on]:bg-primary/12 data-[state=on]:text-primary"
            >
              {label}
            </Toggle>
          ))}
        </fieldset>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <fieldset aria-label={t('search.roots.label')} className="flex min-w-0 flex-wrap items-center gap-1.5">
          {roots.map((root) => (
            <span
              key={root.path}
              className={cn(
                'group/root inline-flex max-w-64 items-center rounded-full border text-xs',
                root.isOn ? 'border-primary/40 bg-primary/10 text-primary' : 'border-dashed text-muted-foreground',
              )}
            >
              <button
                type="button"
                aria-pressed={root.isOn}
                title={root.path}
                onClick={() => onRootToggle(root.path)}
                className="inline-flex min-w-0 items-center gap-1.5 py-1 pl-2.5"
              >
                <Folder aria-hidden className="size-3.5 shrink-0" />
                <span className="truncate">{root.path.split('\\').pop() || root.path}</span>
              </button>
              <button
                type="button"
                aria-label={t('search.roots.remove', { path: root.path })}
                onClick={() => onRootRemove(root.path)}
                className="rounded-full p-1 pr-1.5 opacity-60 hover:opacity-100"
              >
                <X aria-hidden className="size-3" />
              </button>
            </span>
          ))}
          <Button type="button" variant="ghost" size="xs" onClick={onRootAdd}>
            <Plus aria-hidden />
            {t('search.roots.add')}
          </Button>
        </fieldset>
      </div>
    </section>
  );
}
