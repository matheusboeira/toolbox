import { useState } from 'react';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeSearch } from './CodeSearch.tsx';
import { FileList } from './FileList.tsx';
import { isLibrarySource, type Source } from './scripts.ts';

export type SourceListProps = {
  sources: ReadonlyMap<string, Source>;
  shownUrl: string | undefined;
  isFilesOpen: boolean;
  query: string;
  onPick: (url: string, line: number | undefined) => void;
};

export function SourceList({ sources, shownUrl, isFilesOpen, query, onPick }: SourceListProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const fileCount = [...sources.keys()].filter((url) => !isLibrarySource(url)).length;

  return (
    <div className="flex min-h-0 flex-col gap-2">
      {isFilesOpen && (
        <section
          aria-label={t('debugger.files.label')}
          className="flex min-h-0 flex-1 flex-col gap-2 rounded-xl border bg-card p-2"
        >
          <h2 className="flex items-center px-1 font-medium text-xs">
            {t('debugger.files.label')}
            <span className="ml-auto text-muted-foreground tabular-nums">{fileCount}</span>
          </h2>
          <Input
            type="search"
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            placeholder={t('debugger.files.filter')}
            aria-label={t('debugger.files.filter')}
            spellCheck={false}
            className="h-8"
          />
          <FileList sources={sources} filter={filter} shownUrl={shownUrl} onPick={(url) => onPick(url, undefined)} />
        </section>
      )}
      {query.trim() !== '' && (
        <section
          aria-label={t('debugger.codeSearch.results')}
          className="flex min-h-0 flex-1 flex-col gap-2 rounded-xl border bg-card p-2"
        >
          <CodeSearch sources={sources} query={query} onPick={onPick} />
        </section>
      )}
    </div>
  );
}
