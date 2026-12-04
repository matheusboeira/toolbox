import { cn } from 'cn';
import { Search } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { APP_PAGES, type AppPage, PAGE_ICONS, pageShortcut } from '@/lib/app-pages.ts';
import { type FoundTool, findTools } from '@/lib/tool-search.ts';

/**
 * The cards are few and filtered here, so there is no search to wait for.
 */
const FILTER_DELAY_MILLISECONDS = 0;

const HORIZONTAL_MOVES: Readonly<Record<string, number>> = { ArrowRight: 1, ArrowLeft: -1 };

const VERTICAL_MOVES: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1 };

export type ToolPickerProps = {
  page: AppPage;
  livePages: ReadonlySet<AppPage>;
  onPick: (page: AppPage) => void;
  onClose: () => void;
};

/**
 * Every tool as a card, filtered by its name and description: arrows move across the grid, Enter opens, Esc closes.
 */
export function ToolPicker({ page, livePages, onPick, onClose }: ToolPickerProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const [highlighted, setHighlighted] = useState<AppPage | undefined>(page);
  const gridRef = useRef<HTMLDivElement>(null);
  const tools = findTools(
    query,
    APP_PAGES.map((option) => ({
      id: option,
      title: t(`pages.${option}.title`),
      description: t(`pages.${option}.description`),
    })),
  );
  const found = tools.map((tool) => tool.id);
  const current = found.find((option) => option === highlighted) ?? found[0];

  function changeQuery(typed: string) {
    setQuery(typed);
    setHighlighted(undefined);
  }

  function columnCount(): number {
    const grid = gridRef.current;

    return grid === null ? 1 : getComputedStyle(grid).gridTemplateColumns.split(' ').length;
  }

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter' && current !== undefined) onPick(current);

    const move = HORIZONTAL_MOVES[event.key] ?? (VERTICAL_MOVES[event.key] ?? 0) * columnCount();
    if (move === 0 || current === undefined) return;

    event.preventDefault();
    const index = Math.min(Math.max(found.indexOf(current) + move, 0), found.length - 1);
    setHighlighted(found[index] ?? current);
  }

  return (
    <Dialog open onOpenChange={(isOpen) => !isOpen && onClose()}>
      <DialogContent
        showCloseButton={false}
        aria-describedby={undefined}
        className="top-[9vh] max-h-[78vh] translate-y-0 grid-rows-[auto_minmax(0,1fr)_auto] gap-0 overflow-hidden p-0 sm:max-w-3xl"
      >
        <DialogTitle className="sr-only">{t('app.picker.title')}</DialogTitle>
        <div className="flex items-center gap-2 border-b px-3 py-2">
          <Search aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          <SearchInput
            autoFocus
            value={query}
            onValueChange={changeQuery}
            delayMilliseconds={FILTER_DELAY_MILLISECONDS}
            onKeyDown={handleKey}
            placeholder={t('app.picker.placeholder')}
            aria-label={t('app.picker.placeholder')}
            className="border-0 shadow-none focus-visible:ring-0 dark:bg-transparent"
          />
          <Kbd>Esc</Kbd>
        </div>
        <div
          ref={gridRef}
          className="grid auto-rows-max grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-2.5 overflow-y-auto p-3.5"
        >
          {tools.length === 0 ? (
            <p className="col-span-full py-8 text-center text-muted-foreground">
              {t('app.picker.empty', { query: query.trim() })}
            </p>
          ) : (
            tools.map((tool) => (
              <ToolCard
                key={tool.id}
                tool={tool}
                isOpen={tool.id === page}
                isLive={livePages.has(tool.id)}
                isHighlighted={tool.id === current}
                onPick={() => onPick(tool.id)}
              />
            ))
          )}
        </div>
        <PickerHints />
      </DialogContent>
    </Dialog>
  );
}

type ToolCardProps = {
  tool: FoundTool<AppPage>;
  isOpen: boolean;
  isLive: boolean;
  isHighlighted: boolean;
  onPick: () => void;
};

function ToolCard({ tool, isOpen, isLive, isHighlighted, onPick }: ToolCardProps) {
  const { t } = useTranslation();
  const Icon = PAGE_ICONS[tool.id];
  const shortcut = pageShortcut(tool.id);

  return (
    <button
      type="button"
      tabIndex={-1}
      aria-current={isOpen ? 'page' : undefined}
      onClick={onPick}
      className={cn(
        'flex min-h-32 flex-col gap-2.5 rounded-xl border bg-card p-3.5 text-left transition-colors hover:border-primary/40 hover:bg-primary/10',
        isHighlighted && 'border-primary/40 bg-primary/10 ring-2 ring-ring/40',
      )}
    >
      <span className="flex min-w-0 items-center gap-2.5">
        <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-primary/10 text-primary-ink">
          <Icon aria-hidden className="size-5" />
        </span>
        <span className="truncate font-semibold text-sm">
          <HighlightedText text={t(`pages.${tool.id}.title`)} ranges={tool.titleRanges} />
        </span>
        {isOpen && (
          <span className="ml-auto shrink-0 rounded-md bg-selected px-1.5 py-0.5 font-medium text-xs">
            {t('app.picker.open')}
          </span>
        )}
      </span>
      <span className="line-clamp-2 flex-1 text-muted-foreground">
        <HighlightedText text={t(`pages.${tool.id}.description`)} ranges={tool.descriptionRanges} />
      </span>
      <span className="flex items-center gap-2 text-muted-foreground text-xs">
        {isLive && (
          <span className="flex items-center gap-1.5">
            <span aria-hidden className="size-2 rounded-full bg-running" />
            {t('app.picker.live')}
          </span>
        )}
        {shortcut !== undefined && <Kbd className="ml-auto">{shortcut}</Kbd>}
      </span>
    </button>
  );
}

function PickerHints() {
  const { t } = useTranslation();

  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1 border-t px-3.5 py-2 text-muted-foreground text-xs">
      <span className="flex items-center gap-1">
        <Kbd>↑</Kbd>
        <Kbd>↓</Kbd>
        <Kbd>←</Kbd>
        <Kbd>→</Kbd>
        {t('app.picker.hints.move')}
      </span>
      <span className="flex items-center gap-1">
        <Kbd>Enter</Kbd>
        {t('app.picker.hints.open')}
      </span>
      <span className="flex items-center gap-1">
        <Kbd>Ctrl+1…</Kbd>
        {t('app.picker.hints.direct')}
      </span>
    </div>
  );
}
