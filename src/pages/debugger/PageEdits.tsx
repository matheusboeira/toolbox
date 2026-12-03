import { Pencil, PencilOff, RefreshCw } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { DebuggerState } from './useDebugger.ts';

export type PageEditsProps = {
  debug: Pick<DebuggerState, 'isEditingOn' | 'changeEditingOn' | 'isReloadPending' | 'reloadPage'>;
};

/**
 * Edits are kept per page origin and only run after a reload, so both controls act on the page, not on a file.
 */
export function PageEdits({ debug }: PageEditsProps) {
  const { t, errorText } = useTranslation();

  function reload() {
    debug
      .reloadPage()
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.reloadFailed'), { description: errorText(error) }));
  }

  function changeEditingOn(isOn: boolean) {
    debug
      .changeEditingOn(isOn)
      .then(() => toast.success(t(isOn ? 'debugger.storedEdits.turnedOn' : 'debugger.storedEdits.turnedOff')))
      .catch((error: unknown) =>
        toast.error(t('debugger.storedEdits.switchFailed'), { description: errorText(error) }),
      );
  }

  return (
    <>
      <Toggle
        variant="outline"
        pressed={debug.isEditingOn}
        onPressedChange={changeEditingOn}
        title={t(debug.isEditingOn ? 'debugger.storedEdits.on' : 'debugger.storedEdits.off')}
      >
        {debug.isEditingOn ? <Pencil aria-hidden /> : <PencilOff aria-hidden />}
        {t('debugger.storedEdits.label')}
      </Toggle>
      {debug.isReloadPending && (
        <Button type="button" title={t('debugger.lineEdit.reloadPending')} onClick={reload}>
          <RefreshCw aria-hidden />
          {t('debugger.lineEdit.reloadAction')}
        </Button>
      )}
    </>
  );
}
