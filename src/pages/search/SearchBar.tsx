import { cn } from 'cn';
import { Funnel, History } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, type RefObject, useState } from 'react';
import { type ContentOptions, SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { FileScopeChip, FileScopeFields } from '@/components/FileScopeFields.tsx';
import { ShortcutsHelp } from '@/components/ShortcutsHelp.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Input } from '@/components/ui/input.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { EVERY_FILE, type FileScope, isScoped } from '@/lib/file-scope.ts';
import { MODE_ICONS } from './mode-icons.ts';
import { RootsMenu } from './RootsMenu.tsx';
import type { SearchRoot } from './useSearchRoots.ts';

export const OPTION_TOGGLES = [
  { option: 'isCaseSensitive', label: 'Aa' },
  { option: 'isWholeWord', label: 'ab' },
  { option: 'isRegex', label: '.*' },
] as const;

const SHORTCUT_GROUPS = [
  {
    group: 'search',
    shortcuts: [
      { keys: ['Ctrl', 'K'], action: 'palette' },
      { keys: ['Ctrl', 'L'], action: 'focus' },
      { keys: ['↓'], action: 'history' },
      { keys: ['Tab'], action: 'accept' },
      { keys: ['Ctrl', 'Enter'], action: 'openFavorite' },
    ],
  },
  {
    group: 'results',
    shortcuts: [
      { keys: ['↑', '↓'], action: 'move' },
      { keys: ['PgUp', 'PgDn'], action: 'jump' },
      { keys: ['Enter'], action: 'open' },
    ],
  },
  {
    group: 'preview',
    shortcuts: [{ keys: ['Ctrl', 'F'], action: 'find' }],
  },
] as const;

export type SearchBarProps = {
  inputRef: RefObject<HTMLInputElement | null>;
  text: string;
  mode: SearchMode;
  options: ContentOptions;
  scope: FileScope;
  roots: SearchRoot[];
  onTextChange: (text: string) => void;
  onModeChange: (mode: SearchMode) => void;
  onOptionsChange: (options: ContentOptions) => void;
  onScopeChange: (scope: FileScope) => void;
  onRootToggle: (path: string) => void;
  onRootRemove: (path: string) => void;
  onRootAdd: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  /**
   * The rest of a recent search that starts with what is typed, drawn after the text; Tab accepts it.
   */
  ghost: string | undefined;
  isHistoryOpen: boolean;
  onHistoryToggle: () => void;
  onInputBlur: () => void;
  suggestions: ReactNode;
};

export function SearchBar(props: SearchBarProps) {
  const { scope, onScopeChange } = props;
  const { t } = useTranslation();
  const [isScopeShown, setIsScopeShown] = useState(isScoped(scope));

  return (
    <section aria-label={t('search.region')} className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <ModePicker mode={props.mode} onModeChange={props.onModeChange} />
        <SearchField {...props} />
        <Button
          type="button"
          variant="outline"
          size="icon"
          aria-expanded={isScopeShown}
          aria-label={t('search.filter.label')}
          title={t('search.filter.label')}
          onClick={() => setIsScopeShown(!isScopeShown)}
          className={cn('shrink-0', isScopeShown && 'bg-accent', isScoped(scope) && 'text-primary-ink')}
        >
          <Funnel aria-hidden />
        </Button>
        <RootsMenu
          roots={props.roots}
          onToggle={props.onRootToggle}
          onRemove={props.onRootRemove}
          onAdd={props.onRootAdd}
        />
        <SearchShortcuts />
      </div>
      {isScopeShown && (
        <FileScopeFields scope={scope} onScopeChange={onScopeChange} className="grid gap-3 sm:grid-cols-2" />
      )}
      {!isScopeShown && isScoped(scope) && (
        <div className="flex max-w-full self-start">
          <FileScopeChip scope={scope} onOpen={() => setIsScopeShown(true)} onClear={() => onScopeChange(EVERY_FILE)} />
        </div>
      )}
    </section>
  );
}

type ModePickerProps = Pick<SearchBarProps, 'mode' | 'onModeChange'>;

function ModePicker({ mode, onModeChange }: ModePickerProps) {
  const { t } = useTranslation();

  function changeMode(value: string) {
    const picked = SEARCH_MODES.find((option) => option === value);

    if (picked !== undefined) onModeChange(picked);
  }

  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      value={mode}
      onValueChange={changeMode}
      aria-label={t('search.modes.label')}
      className="shrink-0"
    >
      {SEARCH_MODES.map((option) => {
        const Icon = MODE_ICONS[option];

        return (
          <ToggleGroupItem
            key={option}
            value={option}
            aria-label={t(`search.modes.${option}`)}
            title={t(`search.modes.${option}`)}
            className="group/mode min-w-10 data-[state=on]:bg-selected data-[state=on]:px-3"
          >
            <Icon aria-hidden />
            <span className="hidden group-data-[state=on]/mode:inline">{t(`search.modes.${option}`)}</span>
          </ToggleGroupItem>
        );
      })}
    </ToggleGroup>
  );
}

function SearchField({
  inputRef,
  text,
  mode,
  options,
  onTextChange,
  onOptionsChange,
  onKeyDown,
  ghost,
  isHistoryOpen,
  onHistoryToggle,
  onInputBlur,
  suggestions,
}: SearchBarProps) {
  const { t } = useTranslation();
  const isContent = mode === 'content';

  return (
    <div className="relative min-w-40 flex-1">
      <Toggle
        size="sm"
        title={t('search.history.open')}
        aria-label={t('search.history.open')}
        pressed={isHistoryOpen}
        onMouseDown={(event) => event.preventDefault()}
        onPressedChange={onHistoryToggle}
        className="absolute top-1/2 left-1 z-10 h-7 min-w-7 -translate-y-1/2 px-1.5 text-muted-foreground"
      >
        <History aria-hidden />
      </Toggle>
      <Input
        ref={inputRef}
        type="search"
        value={text}
        onChange={(event) => onTextChange(event.target.value)}
        onKeyDown={onKeyDown}
        onBlur={onInputBlur}
        autoComplete="off"
        spellCheck={false}
        placeholder={t(`search.placeholder.${mode}`)}
        aria-label={t('search.input')}
        className="pr-24 pl-9"
      />
      {ghost !== undefined && (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-y-0 right-24 left-[calc(2.25rem+1px)] flex items-center gap-2 overflow-hidden whitespace-pre text-base md:text-sm"
        >
          <span>
            <span className="invisible">{text}</span>
            <span className="text-muted-foreground">{ghost}</span>
          </span>
          <Kbd>Tab</Kbd>
        </div>
      )}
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
            className="h-6 min-w-6 px-1.5 font-mono text-xs data-[state=on]:bg-primary/20 data-[state=on]:text-primary-ink"
          >
            {label}
          </Toggle>
        ))}
      </fieldset>
      {suggestions}
    </div>
  );
}

function SearchShortcuts() {
  const { t } = useTranslation();
  const groups = SHORTCUT_GROUPS.map(({ group, shortcuts }) => ({
    title: t(`search.shortcuts.groups.${group}`),
    shortcuts: shortcuts.map(({ keys, action }) => ({ keys, label: t(`search.shortcuts.actions.${action}`) })),
  }));

  return <ShortcutsHelp groups={groups} />;
}
