import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { FileList } from './FileList.tsx';
import type { SourceSearchMode } from './SourceSearchBar.tsx';
import type { Source } from './scripts.ts';

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  mode: SourceSearchMode;
  query: string;
  onPick: (url: string, line: number | undefined) => void;
};

export function SourceList({ sources, shownUrl, mode, query, onPick }: SourceListProps) {
  const { t } = useTranslation();

  return (
    <section
      aria-label={t(`debugger.sourceSearch.${mode}.results`)}
      className="flex min-h-0 flex-col gap-2 rounded-xl border bg-card p-2"
    >
      {mode === 'files' ? (
        <FileList sources={sources} filter={query} shownUrl={shownUrl} onPick={(url) => onPick(url, undefined)} />
      ) : (
        <CodeSearch sources={sources} query={query} onPick={onPick} />
      )}
    </section>
  );
}
