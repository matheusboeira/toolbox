import { cn } from 'cn';
import { AppWindow, Code, FileText, Folder, Plus, Search, SearchCode, X } from 'lucide-react';
import type { KeyboardEvent, RefObject } from 'react';
import { type ContentOptions, SEARCH_MODES, type SearchMode } from '@/api/search.ts';
import { Button } from '@/components/ui/button.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import type { SearchRoot } from './useSearchRoots.ts';

const MODE_LABELS: Readonly<Record<SearchMode, { readonly label: string; readonly icon: typeof Search }>> = {
  all: { label: 'All files', icon: Search },
  apps: { label: 'Programs', icon: AppWindow },
  documents: { label: 'Documents', icon: FileText },
  content: { label: 'Inside code', icon: Code },
};

const OPTION_TOGGLES = [
  { option: 'isCaseSensitive', label: 'Aa', title: 'Match case' },
  { option: 'isWholeWord', label: 'ab', title: 'Match whole word' },
  { option: 'isRegex', label: '.*', title: 'Use regular expression' },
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
}: SearchBarProps) {
  const isContent = mode === 'content';

  return (
    <section aria-label="Search" className="flex flex-col gap-3 rounded-xl border bg-card p-3">
      <div className="flex items-center gap-2">
        <label className="flex h-11 min-w-0 flex-1 items-center gap-3 rounded-lg border border-transparent bg-muted px-3 focus-within:border-ring focus-within:bg-card focus-within:ring-3 focus-within:ring-ring/30">
          {isContent ? (
            <SearchCode aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          ) : (
            <Search aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          )}
          <input
            ref={inputRef}
            value={text}
            onChange={(event) => onTextChange(event.target.value)}
            onKeyDown={onKeyDown}
            autoComplete="off"
            spellCheck={false}
            placeholder={isContent ? 'Search text inside your code…' : 'Search file names…'}
            aria-label="Search"
            className="min-w-0 flex-1 bg-transparent text-base outline-none placeholder:text-muted-foreground"
          />
          <Kbd>Ctrl K</Kbd>
        </label>
        <fieldset aria-label="Text options" className="flex gap-1">
          {OPTION_TOGGLES.map(({ option, label, title }) => (
            <Toggle
              key={option}
              variant="outline"
              size="lg"
              title={title}
              aria-label={title}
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
        <fieldset aria-label="What to search" className="inline-flex gap-0.5 rounded-lg bg-muted p-0.5">
          {SEARCH_MODES.map((option) => {
            const { label, icon: Icon } = MODE_LABELS[option];

            return (
              <button
                key={option}
                type="button"
                aria-pressed={option === mode}
                onClick={() => onModeChange(option)}
                className={cn(
                  'inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-muted-foreground text-sm transition-colors hover:text-foreground',
                  option === mode && 'bg-card font-medium text-foreground shadow-xs',
                )}
              >
                <Icon aria-hidden className="size-3.5" />
                {label}
              </button>
            );
          })}
        </fieldset>
        <span aria-hidden className="mx-1 h-5 w-px bg-border" />
        <fieldset aria-label="Folders to search" className="flex min-w-0 flex-wrap items-center gap-1.5">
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
                aria-label={`Remove ${root.path}`}
                onClick={() => onRootRemove(root.path)}
                className="rounded-full p-1 pr-1.5 opacity-60 hover:opacity-100"
              >
                <X aria-hidden className="size-3" />
              </button>
            </span>
          ))}
          <Button type="button" variant="ghost" size="xs" onClick={onRootAdd}>
            <Plus aria-hidden />
            Folder
          </Button>
        </fieldset>
      </div>
    </section>
  );
}
