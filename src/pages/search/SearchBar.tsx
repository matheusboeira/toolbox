import { Search } from 'lucide-react';
import { Fragment, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { type ContentOptions, SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { Input } from '@/components/ui/input.tsx';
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
import { RootsMenu } from './RootsMenu.tsx';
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
    <section aria-label={t('search.region')} className="flex flex-col">
      <div className="flex items-center gap-2">
        <div className="relative min-w-40 flex-1">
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
            className="pr-24 pl-8"
          />
          <fieldset
            aria-label={t('search.options.label')}
            className="absolute top-1/2 right-1 flex -translate-y-1/2 gap-0.5"
          >
            {OPTION_TOGGLES.map(({ option, label }) => (
              <Toggle
                key={option}
                size="sm"
                title={t(`search.options.${option}`)}
                aria-label={t(`search.options.${option}`)}
                disabled={!isContent}
                pressed={options[option]}
                onPressedChange={(isPressed) => onOptionsChange({ ...options, [option]: isPressed })}
                className="h-6 min-w-6 px-1.5 font-mono text-xs data-[state=on]:bg-primary/15 data-[state=on]:text-primary"
              >
                {label}
              </Toggle>
            ))}
          </fieldset>
          {suggestions}
        </div>
        <Select value={mode} onValueChange={changeMode}>
          <SelectTrigger
            aria-label={t('search.modes.label')}
            className="w-56 shrink-0 max-lg:w-auto max-lg:[&_.mode-label]:hidden"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent position="popper" align="end" sideOffset={4}>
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
                        <span className="mode-label">{t(`search.modes.${option}`)}</span>
                      </SelectItem>
                    );
                  })}
                </SelectGroup>
              </Fragment>
            ))}
          </SelectContent>
        </Select>
        <RootsMenu roots={roots} onToggle={onRootToggle} onRemove={onRootRemove} onAdd={onRootAdd} />
      </div>
    </section>
  );
}
