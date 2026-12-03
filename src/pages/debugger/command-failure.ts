import { toast } from 'sonner';
import { errorText, t } from '@/i18n/translate.ts';

/**
 * One toast per distinct failure: when the connection drops, every pending command fails with the same error at once.
 */
export function showCommandFailure(error: unknown) {
  const description = error instanceof Error ? error.message : errorText(error);

  toast.error(t('debugger.commandFailed'), { id: `debugger.commandFailed:${description}`, description });
}
