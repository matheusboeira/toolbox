import { cn } from 'cn';
import { FileDiff, Pencil, PencilOff, RefreshCw } from 'lucide-react';
import { useId } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button.tsx';
import { Popover, PopoverContent, PopoverDescription, PopoverTrigger } from '@/components/ui/popover.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { Switch } from '@/components/ui/switch.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { editedFiles } from './edited-files.ts';
import type { DebuggerState } from './useDebugger.ts';

const MENU_GAP = 8;

export type PageEditsProps = {
  debug: Pick<DebuggerState, 'isEditingOn' | 'changeEditingOn' | 'isReloadPending' | 'reloadPage' | 'lineEdits'>;
  onShowEdited: () => void;
};

/**
 * Edits are kept per page origin and only run after a reload, so both controls act on the page, not on a file.
 */
export function PageEdits({ debug, onShowEdited }: PageEditsProps) {
  const { t, errorText } = useTranslation();
  const switchId = useId();
  const editedCount = editedFiles(debug.lineEdits.values()).length;
  const reloadAction = { label: t('debugger.lineEdit.reloadAction'), onClick: reload };

  function reload() {
    debug
      .reloadPage()
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.reloadFailed'), { description: errorText(error) }));
  }

  function changeEditingOn(isOn: boolean) {
    debug
      .changeEditingOn(isOn)
      .then(() =>
        isOn
          ? toast.success(t('debugger.storedEdits.turnedOn'), { action: reloadAction })
          : toast.warning(t('debugger.storedEdits.turnedOff'), { action: reloadAction }),
      )
      .catch((error: unknown) =>
        toast.error(t('debugger.storedEdits.switchFailed'), { description: errorText(error) }),
      );
  }

  return (
    <>
      <Popover>
        <PopoverTrigger asChild>
          <Button type="button" variant="outline">
            {debug.isEditingOn ? <Pencil aria-hidden /> : <PencilOff aria-hidden />}
            {t('debugger.storedEdits.label')}
            <span
              aria-hidden
              className={cn('size-2 shrink-0 rounded-full', debug.isEditingOn ? 'bg-success' : 'bg-destructive')}
            />
          </Button>
        </PopoverTrigger>
        <PopoverContent align="start" sideOffset={MENU_GAP} className="w-80">
          <div className="flex items-center justify-between gap-3 font-medium text-sm">
            <label htmlFor={switchId}>{t('debugger.storedEdits.use')}</label>
            <Switch id={switchId} checked={debug.isEditingOn} onCheckedChange={changeEditingOn} />
          </div>
          <PopoverDescription>
            {t(debug.isEditingOn ? 'debugger.storedEdits.on' : 'debugger.storedEdits.off')}
          </PopoverDescription>
          <Separator />
          <div className="flex items-center justify-between gap-3 text-sm">
            <span className="text-muted-foreground">{t('debugger.storedEdits.files', { count: editedCount })}</span>
            <Button type="button" variant="outline" size="sm" disabled={editedCount === 0} onClick={onShowEdited}>
              <FileDiff aria-hidden />
              {t('debugger.storedEdits.show')}
            </Button>
          </div>
        </PopoverContent>
      </Popover>
      {debug.isReloadPending && (
        <Button type="button" title={t('debugger.lineEdit.reloadPending')} onClick={reload}>
          <RefreshCw aria-hidden />
          {t('debugger.lineEdit.reloadAction')}
        </Button>
      )}
    </>
  );
}
