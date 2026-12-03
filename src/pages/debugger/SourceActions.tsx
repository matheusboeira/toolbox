import { Copy, Lock, LockOpen, Pencil, PencilOff, RefreshCw, RotateCcw, Save } from 'lucide-react';
import { toast } from 'sonner';
import { saveSourceLines } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { editedLineCount, unsavedChanges } from './line-edit.ts';
import { folderName, projectPath } from './project-folder.ts';
import { toastWithReload } from './reload-toast.ts';
import type { LineEditing } from './SourceView.tsx';
import type { Source } from './scripts.ts';
import { useProjectFolder } from './useProjectFolder.ts';

/**
 * Saving into the project folder works but stays hidden until it has been tried on real projects;
 * until then the edited file is copied and pasted by hand.
 */
const IS_SAVING_SHOWN = false;

export type SourceActionsProps = {
  source: Source;
  lineEditing: LineEditing;
};

export function SourceActions({ source, lineEditing }: SourceActionsProps) {
  const { t, errorText } = useTranslation();
  const editCount = editedLineCount(lineEditing.lineEdits.values(), source.url);

  function copy() {
    navigator.clipboard
      .writeText(source.lines.join('\n'))
      .then(() => toast.success(t('debugger.lineEdit.copied')))
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.copyFailed'), { description: errorText(error) }));
  }

  function reload() {
    lineEditing
      .reloadPage()
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.reloadFailed'), { description: errorText(error) }));
  }

  function restoreAll() {
    lineEditing
      .restoreFile(source.url)
      .then(() => toastWithReload(t('debugger.lineEdit.restoredAll'), lineEditing.reloadPage))
      .catch((error: unknown) =>
        toast.error(t('debugger.lineEdit.failed'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  function changeEditingOn(isOn: boolean) {
    lineEditing
      .changeEditingOn(isOn)
      .then(() =>
        toastWithReload(
          t(isOn ? 'debugger.storedEdits.turnedOn' : 'debugger.storedEdits.turnedOff'),
          lineEditing.reloadPage,
        ),
      )
      .catch((error: unknown) =>
        toast.error(t('debugger.storedEdits.switchFailed'), { description: errorText(error) }),
      );
  }

  return (
    <div className="ml-auto flex shrink-0 items-center gap-1">
      <Toggle
        variant="outline"
        size="sm"
        pressed={lineEditing.isEditingOn}
        onPressedChange={changeEditingOn}
        title={t(lineEditing.isEditingOn ? 'debugger.storedEdits.on' : 'debugger.storedEdits.off')}
      >
        {lineEditing.isEditingOn ? <Pencil aria-hidden /> : <PencilOff aria-hidden />}
        {t('debugger.storedEdits.label')}
      </Toggle>
      {IS_SAVING_SHOWN && <SaveToProject source={source} lineEditing={lineEditing} />}
      {editCount > 0 && (
        <span className="flex h-7 items-center gap-1 rounded-md border pl-2 text-[0.8rem]">
          <span aria-hidden className="size-2 rounded-sm bg-match" />
          {t('debugger.lineEdit.count', { count: editCount })}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            title={t('debugger.lineEdit.restoreAll')}
            onClick={restoreAll}
            className="text-muted-foreground"
          >
            <RotateCcw aria-hidden />
            {t('debugger.lineEdit.undo')}
          </Button>
        </span>
      )}
      <Button
        type="button"
        variant={lineEditing.isReloadPending ? 'default' : 'outline'}
        size="sm"
        disabled={!lineEditing.isReloadPending}
        title={t(lineEditing.isReloadPending ? 'debugger.lineEdit.reloadPending' : 'debugger.lineEdit.reloadIdle')}
        onClick={reload}
      >
        <RefreshCw aria-hidden />
        {t('debugger.lineEdit.reloadAction')}
      </Button>
      <Button type="button" variant="outline" size="sm" title={t('debugger.lineEdit.copyTitle')} onClick={copy}>
        <Copy aria-hidden />
        {t('debugger.lineEdit.copy')}
      </Button>
    </div>
  );
}

function SaveToProject({ source, lineEditing }: Pick<SourceActionsProps, 'source' | 'lineEditing'>) {
  const { t, errorText } = useTranslation();
  const { project, choose, toggleEditable } = useProjectFolder(lineEditing.origin);
  const changes = unsavedChanges(lineEditing.lineEdits.values(), source);
  const relative = projectPath(source.url);
  const isEditable = project?.isEditable === true;
  const lockLabel = t(isEditable ? 'debugger.project.lock' : 'debugger.project.unlock');
  const blocker = saveBlocker(changes.length > 0, isEditable, relative !== undefined);

  function save() {
    if (project === undefined || relative === undefined) return;

    saveSourceLines(project.folder, relative, changes)
      .then((path) => {
        lineEditing.markSaved(source.url);
        toast.success(t('debugger.project.saved', { path }));
      })
      .catch((error: unknown) => toast.error(t('debugger.project.saveFailed'), { description: errorText(error) }));
  }

  return (
    <>
      {project !== undefined && (
        <Button
          type="button"
          variant="ghost"
          size="xs"
          title={t('debugger.project.change', { folder: project.folder })}
          onClick={choose}
          className="max-w-40 text-muted-foreground"
        >
          <span className="truncate">{folderName(project.folder)}</span>
        </Button>
      )}
      <Toggle
        size="sm"
        pressed={isEditable}
        onPressedChange={toggleEditable}
        aria-label={lockLabel}
        title={lockLabel}
        className="text-muted-foreground"
      >
        {isEditable ? <LockOpen aria-hidden /> : <Lock aria-hidden />}
      </Toggle>
      <span title={t(blocker ?? 'debugger.project.saveTitle')}>
        <Button type="button" size="sm" disabled={blocker !== undefined} onClick={save}>
          <Save aria-hidden />
          {t('debugger.project.save')}
        </Button>
      </span>
    </>
  );
}

function saveBlocker(hasChanges: boolean, isEditable: boolean, hasPath: boolean) {
  if (!hasChanges) return 'debugger.project.nothingToSave';
  if (!isEditable) return 'debugger.project.readOnly';
  if (!hasPath) return 'debugger.project.noPath';

  return undefined;
}
