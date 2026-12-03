import { FileCode, HardDrive } from 'lucide-react';
import { useState } from 'react';
import { QuickPicker } from '@/components/QuickPicker.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { diskUrl, type ProjectPlace, relativeTo } from './disk-hits.ts';
import { quickOpenFiles } from './quick-open.ts';
import type { Source } from './scripts.ts';
import { useDiskNames } from './useDiskSearch.ts';

export type QuickOpenProps = {
  sources: ReadonlyMap<string, Source>;
  recentUrls: readonly string[];
  project: ProjectPlace | undefined;
  onPick: (url: string) => void;
  onClose: () => void;
};

/**
 * The files the page loaded, and while a project folder is set, the ones on disk the page has not loaded yet.
 */
export function QuickOpen({ sources, recentUrls, project, onPick, onClose }: QuickOpenProps) {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const found = useDiskNames(project?.folder, query);
  const diskUrls = project === undefined ? [] : found.flatMap((file) => urlOnDisk(project, file.path) ?? []);
  const files = quickOpenFiles(query, [...sources.keys(), ...diskUrls], recentUrls);

  return (
    <QuickPicker
      title={t('debugger.quickOpen.title')}
      placeholder={t('debugger.quickOpen.placeholder')}
      emptyText={t('debugger.quickOpen.empty')}
      query={query}
      onQueryChange={setQuery}
      items={files.map((file) => ({
        id: file.url,
        label: file.name,
        ranges: file.ranges,
        detail: file.folder,
        icon: sources.has(file.url) ? FileCode : HardDrive,
      }))}
      onPick={(url) => {
        onPick(url);
        onClose();
      }}
      onClose={onClose}
    />
  );
}

function urlOnDisk(project: ProjectPlace, path: string): string | undefined {
  const relative = relativeTo(project.folder, path);

  return relative === undefined ? undefined : diskUrl(project, relative);
}
