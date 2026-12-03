import { FileCode } from 'lucide-react';
import { Kbd } from '@/components/ui/kbd.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { pathOf } from './scripts.ts';

const SHORTCUTS = [
  { action: 'quickOpen', keys: 'Ctrl+P' },
  { action: 'filterFiles', keys: 'Ctrl+F' },
  { action: 'searchCode', keys: 'Ctrl+Shift+F' },
] as const;

export type NoSourceOpenProps = { recentUrls: readonly string[]; onOpen: (url: string) => void };

export function NoSourceOpen({ recentUrls, onOpen }: NoSourceOpenProps) {
  const { t } = useTranslation();

  return (
    <div className="grid flex-1 place-items-center overflow-y-auto p-10 text-sm">
      <div className="flex w-full max-w-sm flex-col gap-5">
        <p className="text-muted-foreground">{t('debugger.pickSource')}</p>
        {recentUrls.length > 0 && (
          <section aria-label={t('debugger.recentFiles')} className="flex flex-col gap-1">
            <h2 className="mb-1 text-muted-foreground text-xs">{t('debugger.recentFiles')}</h2>
            {recentUrls.map((url) => (
              <RecentFile key={url} url={url} onOpen={onOpen} />
            ))}
          </section>
        )}
        <ul className="flex flex-col gap-2 text-muted-foreground text-xs">
          {SHORTCUTS.map(({ action, keys }) => (
            <li key={action} className="flex items-center justify-between gap-3">
              {t(`debugger.shortcuts.actions.${action}`)}
              <Kbd>{keys}</Kbd>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

function RecentFile({ url, onOpen }: { url: string; onOpen: (url: string) => void }) {
  const path = pathOf(url);
  const slash = path.lastIndexOf('/');

  return (
    <button
      type="button"
      title={path}
      onClick={() => onOpen(url)}
      className="flex min-w-0 items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-accent"
    >
      <FileCode aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <span className="shrink-0">{path.slice(slash + 1)}</span>
      <span className="truncate text-muted-foreground text-xs">{path.slice(0, slash)}</span>
    </button>
  );
}
