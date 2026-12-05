import { Copy, Lock, LockOpen, RotateCcw, Save, SquareArrowOutUpRight } from 'lucide-react';
import { toast } from 'sonner';
import { saveSourceLines } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { goToFile } from '@/pages/search/go-to-file.ts';
import { diskPathOf } from './disk-hits.ts';
import { editedLineCount, unsavedChanges } from './line-edit.ts';
import { folderName, projectPath } from './project-folder.ts';
import type { LineEditing } from './SourceView.tsx';
import { isReadOnlySource, type Source } from './scripts.ts';
import type { FileEditing } from './useFileEditing.ts';

/**
 * Saving into the project folder works but stays hidden until it has been tried on real projects;
 * until then the edited file is copied and pasted by hand.
 */
const IS_SAVING_SHOWN = false;

export type SourceActionsProps = {
  source: Source;
  lineEditing: LineEditing;
  fileEditing: FileEditing;
};

export function SourceActions({ source, lineEditing, fileEditing }: SourceActionsProps) {
  const { t, errorText } = useTranslation();
  const editCount = editedLineCount(lineEditing.lineEdits.values(), source.url);

  function copy() {
    navigator.clipboard
      .writeText(source.lines.join('\n'))
      .then(() => toast.success(t('debugger.lineEdit.copied')))
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.copyFailed'), { description: errorText(error) }));
  }

  function restoreAll() {
    lineEditing
      .restoreFile(source.url)
      .then(() => toast.success(t('debugger.lineEdit.restoredAll')))
      .catch((error: unknown) =>
        toast.error(t('debugger.lineEdit.failed'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  return (
    <div className="ml-auto flex shrink-0 items-center gap-1">
      {IS_SAVING_SHOWN && <SaveToProject source={source} lineEditing={lineEditing} />}
      {editCount > 0 && (
        <span className="flex h-7 items-center gap-1 rounded-md border pl-2 text-[0.8rem]">
          <span aria-hidden className="size-2 rounded-sm bg-edited" />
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
      <GoToFileButton source={source} lineEditing={lineEditing} />
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        aria-label={t('debugger.lineEdit.copyTitle')}
        title={t('debugger.lineEdit.copyTitle')}
        onClick={copy}
        className="text-muted-foreground"
      >
        <Copy aria-hidden />
      </Button>
      <EditLock fileEditing={fileEditing} isReadOnly={isReadOnlySource(source)} />
    </div>
  );
}

function GoToFileButton({ source, lineEditing }: Pick<SourceActionsProps, 'source' | 'lineEditing'>) {
  const { t } = useTranslation();
  const { project } = lineEditing.projectFolder;
  const path = project === undefined ? undefined : diskPathOf(project.folder, source.url);
  const label = t(path === undefined ? 'debugger.lineEdit.goToFileNoProject' : 'debugger.lineEdit.goToFile');

  return (
    <span title={path ?? label}>
      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        aria-label={label}
        disabled={path === undefined}
        onClick={() => path !== undefined && goToFile(path, undefined)}
        className="text-muted-foreground"
      >
        <SquareArrowOutUpRight aria-hidden />
      </Button>
    </span>
  );
}

/**
 * Locking again leaves the editor without applying, as Esc does.
 */
function EditLock({ fileEditing, isReadOnly }: { fileEditing: FileEditing; isReadOnly: boolean }) {
  const { t } = useTranslation();
  const isUnlocked = fileEditing.editing !== undefined;
  const label = t(isReadOnly ? 'debugger.lineEdit.readOnly' : lockLabelKey(fileEditing.isEditingOn, isUnlocked));

  return (
    <Toggle
      size="icon-sm"
      pressed={isUnlocked}
      disabled={!fileEditing.isEditingOn}
      onPressedChange={(isPressed) => (isPressed ? fileEditing.unlock() : fileEditing.cancel())}
      aria-label={label}
      title={label}
      className="text-muted-foreground"
    >
      {isUnlocked ? <LockOpen aria-hidden /> : <Lock aria-hidden />}
    </Toggle>
  );
}

function lockLabelKey(isEditingOn: boolean, isUnlocked: boolean) {
  if (!isEditingOn) return 'debugger.lineEdit.editingOff';

  return isUnlocked ? 'debugger.lineEdit.lock' : 'debugger.lineEdit.unlock';
}

function SaveToProject({ source, lineEditing }: Pick<SourceActionsProps, 'source' | 'lineEditing'>) {
  const { t, errorText } = useTranslation();
  const { project, choose, toggleEditable } = lineEditing.projectFolder;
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
        size="icon-sm"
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
