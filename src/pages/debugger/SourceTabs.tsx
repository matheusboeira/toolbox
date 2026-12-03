import { cn } from 'cn';
import { ArrowLeft, ArrowRight, LocateFixed, X } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import { Kbd } from '@/components/ui/kbd.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { FileTab } from './open-files.ts';
import { pathOf } from './scripts.ts';
import type { OpenFilesState } from './useOpenFiles.ts';

/**
 * `onReveal` is undefined while the shown file has no row in the file list.
 */
export type SourceTabsProps = {
  files: OpenFilesState;
  unsavedUrls: ReadonlySet<string>;
  onReveal: (() => void) | undefined;
};

const TOOLTIP_GAP = 8;

const MIDDLE_BUTTON = 1;

const HISTORY_BUTTONS = [
  { direction: 'back', Icon: ArrowLeft, keys: 'Alt+←' },
  { direction: 'forward', Icon: ArrowRight, keys: 'Alt+→' },
] as const;

export function SourceTabs({ files, unsavedUrls, onReveal }: SourceTabsProps) {
  const { t } = useTranslation();
  const actions = { back: files.goBack, forward: files.goForward };
  const hasPlaces = { back: files.back.length > 0, forward: files.forward.length > 0 };

  if (files.tabs.length === 0 && !hasPlaces.back && !hasPlaces.forward) return null;

  return (
    <div className="flex h-10 min-w-0 shrink-0 items-stretch border-b">
      <div className="flex shrink-0 items-center gap-0.5 border-r px-1">
        {HISTORY_BUTTONS.map(({ direction, Icon, keys }) => (
          <Tooltip key={direction}>
            <TooltipTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                disabled={!hasPlaces[direction]}
                aria-label={t(`debugger.tabs.${direction}`)}
                onClick={actions[direction]}
              >
                <Icon aria-hidden />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="bottom" sideOffset={TOOLTIP_GAP}>
              {t(`debugger.tabs.${direction}`)} <Kbd>{keys}</Kbd>
            </TooltipContent>
          </Tooltip>
        ))}
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              disabled={onReveal === undefined}
              aria-label={t('debugger.tabs.reveal')}
              onClick={onReveal}
            >
              <LocateFixed aria-hidden />
            </Button>
          </TooltipTrigger>
          <TooltipContent side="bottom" sideOffset={TOOLTIP_GAP}>
            {t('debugger.tabs.reveal')}
          </TooltipContent>
        </Tooltip>
      </div>
      <div role="tablist" aria-label={t('debugger.tabs.label')} className="flex min-w-0 flex-1 overflow-x-auto">
        {files.tabs.map((tab) => (
          <SourceTab
            key={tab.url}
            tab={tab}
            isCurrent={tab.url === files.current?.url}
            isUnsaved={unsavedUrls.has(tab.url)}
            files={files}
          />
        ))}
      </div>
    </div>
  );
}

type SourceTabProps = { tab: FileTab; isCurrent: boolean; isUnsaved: boolean; files: OpenFilesState };

function SourceTab({ tab, isCurrent, isUnsaved, files }: SourceTabProps) {
  const { t } = useTranslation();
  const path = pathOf(tab.url);
  const name = path.split('/').at(-1) || path;

  return (
    <div
      className={cn(
        'group flex max-w-56 shrink-0 items-center gap-1 border-r pr-1 text-xs',
        isCurrent ? 'bg-background text-foreground' : 'text-muted-foreground hover:bg-accent',
      )}
      title={path}
    >
      <button
        type="button"
        role="tab"
        aria-selected={isCurrent}
        className={cn('min-w-0 cursor-pointer truncate py-2 pl-3', !tab.isPinned && 'italic')}
        onClick={() => {
          if (!isCurrent) files.visit({ url: tab.url, line: undefined });
        }}
        onDoubleClick={() => files.pin(tab.url)}
        onAuxClick={(event) => {
          if (event.button === MIDDLE_BUTTON) files.close(tab.url);
        }}
      >
        {name}
      </button>
      {isUnsaved && <span aria-hidden className="size-1.5 shrink-0 rounded-full bg-edited" />}
      <button
        type="button"
        aria-label={t('debugger.tabs.close', { name })}
        className={cn(
          'shrink-0 cursor-pointer rounded p-0.5 hover:bg-muted focus-visible:opacity-100 group-hover:opacity-100',
          !isCurrent && 'opacity-0',
        )}
        onClick={() => files.close(tab.url)}
      >
        <X className="size-3" aria-hidden />
      </button>
    </div>
  );
}
