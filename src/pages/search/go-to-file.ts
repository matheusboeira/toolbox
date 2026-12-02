import { toast } from 'sonner';
import { type OpenerInfo, openersFor, openWith } from '@/api/search.ts';
import { errorText, t } from '@/i18n/translate.ts';

export function openFileWith(opener: OpenerInfo, path: string, line: number | undefined): void {
  const label = t(`openers.${opener.labelKey}`);

  openWith(opener.id, path, line)
    .then(() => toast.success(label, { description: path }))
    .catch((error: unknown) =>
      toast.error(t('search.goToFile.openFailed'), { description: `${label}: ${errorText(error)}` }),
    );
}

export function goToFile(path: string, line: number | undefined): void {
  openersFor(path)
    .then(([opener]) => {
      if (opener !== undefined) openFileWith(opener, path, line);
    })
    .catch((error: unknown) => toast.error(t('search.goToFile.openFailed'), { description: errorText(error) }));
}
