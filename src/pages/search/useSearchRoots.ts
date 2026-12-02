import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { defaultRoots } from '@/api/search.ts';
import { errorText, t } from '@/i18n/translate.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';

const STORAGE_KEY = 'toolbox.search.roots';

export type SearchRoot = { path: string; isOn: boolean };

function storedRoots(): SearchRoot[] | undefined {
  const saved = readStored(STORAGE_KEY);
  if (saved === undefined) return undefined;

  try {
    const parsed: unknown = JSON.parse(saved);

    return Array.isArray(parsed) ? parsed.filter(isSearchRoot) : undefined;
  } catch (error) {
    if (error instanceof SyntaxError) return undefined;
    throw error;
  }
}

function isSearchRoot(value: unknown): value is SearchRoot {
  return (
    typeof value === 'object' &&
    value !== null &&
    'path' in value &&
    typeof value.path === 'string' &&
    'isOn' in value &&
    typeof value.isOn === 'boolean'
  );
}

export function useSearchRoots() {
  const [roots, setRoots] = useState<SearchRoot[]>(() => storedRoots() ?? []);
  const searched = roots.filter((root) => root.isOn).map((root) => root.path);

  useEffect(() => {
    if (storedRoots() !== undefined) return;

    defaultRoots()
      .then((paths) => setRoots(paths.map((path) => ({ path, isOn: true }))))
      .catch((error: unknown) => toast.error(t('search.roots.defaultsFailed'), { description: errorText(error) }));
  }, []);

  function save(next: SearchRoot[]) {
    writeStored(STORAGE_KEY, JSON.stringify(next));
    setRoots(next);
  }

  function toggle(path: string) {
    save(roots.map((root) => (root.path === path ? { ...root, isOn: !root.isOn } : root)));
  }

  function remove(path: string) {
    save(roots.filter((root) => root.path !== path));
  }

  function addPicked(picked: string | null) {
    if (picked === null || roots.some((root) => root.path === picked)) return;

    save([...roots, { path: picked, isOn: true }]);
  }

  function add() {
    open({ directory: true, multiple: false, title: t('search.roots.pickerTitle') })
      .then(addPicked)
      .catch((error: unknown) => toast.error(t('search.roots.pickerFailed'), { description: errorText(error) }));
  }

  return { roots, searched, toggle, remove, add };
}
