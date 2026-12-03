import { Undo2 } from 'lucide-react';
import { toast } from 'sonner';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ConfirmAction } from './ConfirmAction.tsx';
import type { EditedFile } from './edited-files.ts';
import { PANEL_FOOTER } from './panel-classes.ts';
import { pathOf } from './scripts.ts';

export type EditedFilesProps = {
  files: readonly EditedFile[];
  onRestore: (url: string) => Promise<void>;
  onRestoreAll: () => Promise<void>;
  onPick: (url: string, line: number) => void;
};

export function EditedFiles({ files, onRestore, onRestoreAll, onPick }: EditedFilesProps) {
  const { t, errorText } = useTranslation();

  function restore(work: Promise<void>) {
    work
      .then(() => toast.success(t('debugger.lineEdit.restoredAll')))
      .catch((error: unknown) => toast.error(t('debugger.lineEdit.failed'), { description: errorText(error) }));
  }

  if (files.length === 0) return <p className="px-1 text-muted-foreground">{t('debugger.edited.empty')}</p>;

  return (
    <>
      <div className="flex min-h-0 flex-1 flex-col gap-px overflow-y-auto">
        {files.map((file) => (
          <EditedRow
            key={file.url}
            file={file}
            onPick={() => onPick(file.url, file.firstLine)}
            onRestore={() => restore(onRestore(file.url))}
          />
        ))}
      </div>
      <div className={PANEL_FOOTER}>
        <span className="truncate">{t('debugger.edited.summary', { count: files.length })}</span>
        <span className="ml-auto flex shrink-0">
          <ConfirmAction
            label={t('debugger.edited.restoreAll')}
            confirmLabel={t('debugger.edited.confirm')}
            cancelLabel={t('debugger.edited.cancel')}
            icon={<Undo2 aria-hidden className="size-3.5" />}
            onConfirm={() => restore(onRestoreAll())}
          />
        </span>
      </div>
    </>
  );
}

type EditedRowProps = { file: EditedFile; onPick: () => void; onRestore: () => void };

function EditedRow({ file, onPick, onRestore }: EditedRowProps) {
  const { t } = useTranslation();
  const path = pathOf(file.url).replace(/^\//, '');
  const cut = path.lastIndexOf('/') + 1;

  return (
    <div className="flex min-w-0 items-center gap-1 rounded-md pr-0.5 hover:bg-accent">
      <button
        type="button"
        title={path}
        onClick={onPick}
        className="flex min-w-0 flex-1 items-center gap-2 py-1 pl-2 text-left text-xs"
      >
        <span aria-hidden className="size-2 shrink-0 rounded-sm bg-edited" />
        <span className="flex min-w-0 flex-1 items-baseline gap-1.5">
          <span className="shrink-0 font-medium">{path.slice(cut)}</span>
          <span className="truncate text-muted-foreground">{path.slice(0, cut)}</span>
        </span>
        <span className="shrink-0 text-muted-foreground tabular-nums">
          {t('debugger.edited.lines', { count: file.lineCount })}
        </span>
      </button>
      <ConfirmAction
        label={t('debugger.edited.restore')}
        confirmLabel={t('debugger.edited.confirm')}
        cancelLabel={t('debugger.edited.cancel')}
        icon={<Undo2 aria-hidden className="size-3.5" />}
        onConfirm={onRestore}
      />
    </div>
  );
}
