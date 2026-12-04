import { useState } from 'react';
import { toast } from 'sonner';
import { readPreview } from '@/api/search.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { goToFile } from '../search/go-to-file.ts';
import { diskPathOf } from './disk-hits.ts';
import type { Place } from './open-files.ts';
import type { Source } from './scripts.ts';

/**
 * A file the page has not loaded (a lazy route, a search hit from the folder, a breakpoint) is read from the project
 * folder before it opens, and shown until the page loads its own copy.
 * A file that is not text (a program, a PDF) opens in its own app instead.
 * shortcut: the read is a preview, so a file over its size limit opens cut short; read it whole if that bites.
 */
export function useDiskFiles(
  folder: string | undefined,
  loaded: ReadonlyMap<string, Source>,
  visit: (place: Place) => void,
) {
  const { t, errorText } = useTranslation();
  const [sources, setSources] = useState<ReadonlyMap<string, Source>>(new Map());

  /**
   * `show` opens the place once its lines are at hand, as a preview unless the caller wants otherwise.
   */
  function pick(place: Place, show: (place: Place) => void = visit) {
    const diskPath = folder === undefined ? undefined : diskPathOf(folder, place.url);
    if (diskPath === undefined || loaded.has(place.url)) return show(place);

    readPreview(diskPath)
      .then((preview) => {
        if (preview.type === 'binary') {
          goToFile(diskPath, undefined);
          return;
        }
        const { lines } = preview;

        setSources((current) =>
          new Map(current).set(place.url, { url: place.url, scriptId: '', sourceIndex: undefined, lines }),
        );
        show(place);
      })
      .catch((error: unknown) => toast.error(t('debugger.codeSearch.readFailed'), { description: errorText(error) }));
  }

  const sourceOf = (url: string | undefined): Source | undefined =>
    url === undefined ? undefined : (loaded.get(url) ?? sources.get(url));

  return { sourceOf, pick };
}
