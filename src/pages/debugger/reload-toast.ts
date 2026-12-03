import { toast } from 'sonner';
import { errorText, t } from '@/i18n/translate.ts';

export function toastWithReload(message: string, reloadPage: () => Promise<void>) {
  toast.success(message, {
    action: {
      label: t('debugger.lineEdit.reload'),
      onClick: () =>
        reloadPage().catch((error: unknown) =>
          toast.error(t('debugger.lineEdit.reloadFailed'), { description: errorText(error) }),
        ),
    },
  });
}
