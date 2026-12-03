import { useState } from 'react';
import { toast } from 'sonner';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { indentUnit } from './code-indent.ts';
import { editAt, hasChanges, rangeOf, rangeText } from './line-edit.ts';
import { toastWithReload } from './reload-toast.ts';
import type { LineEditing } from './SourceView.tsx';
import type { Source } from './scripts.ts';

/**
 * The whole file as the editor starts it, with the caret at the start of the line asked for.
 */
export type Editing = { text: string; caret: number };

export function useFileEditing(source: Source, lineEditing: LineEditing) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<Editing>();
  const [menuLine, setMenuLine] = useState<number>();
  const edits = [...lineEditing.lineEdits.values()];
  const menuEdit = menuLine === undefined ? undefined : editAt(edits, source.url, menuLine);
  const restorable = menuEdit !== undefined && hasChanges(menuEdit) ? menuEdit : undefined;
  const textUpTo = (last: number) => rangeText(source.lines, edits, source.url, { first: 0, last });

  function start(line: number) {
    if (!lineEditing.isEditingOn) return;
    const text = textUpTo(source.lines.length - 1);
    const caret = line === 0 ? 0 : Math.min(textUpTo(line - 1).length + 1, text.length);

    setEditing({ text, caret });
  }

  function report(work: Promise<void>, outcome: 'edited' | 'restored') {
    work
      .then(() => {
        setEditing(undefined);
        toastWithReload(t(`debugger.lineEdit.${outcome}`), lineEditing.reloadPage);
      })
      .catch((error: unknown) =>
        toast.error(t('debugger.lineEdit.failed'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  return {
    editing,
    isEditingOn: lineEditing.isEditingOn,
    indent: indentUnit(source.lines),
    menuLine,
    restorable,
    openMenu: (target: EventTarget | null) => setMenuLine(lineOf(target)),
    start,
    startAt: (target: EventTarget | null) => {
      const line = lineOf(target);
      const isOnButton = target instanceof Element && target.closest('button') !== null;

      if (line !== undefined && !isOnButton) start(line);
    },
    submit: (text: string) => report(lineEditing.editFile(source.url, text), 'edited'),
    cancel: () => setEditing(undefined),
    restore: () => {
      if (restorable === undefined) return;
      const saved = restorable.savedLines.filter((line) => line !== null).join('\n');
      report(lineEditing.editBlock(source.url, rangeOf(restorable), saved), 'restored');
    },
  };
}

function lineOf(target: EventTarget | null): number | undefined {
  const row = target instanceof Element ? target.closest<HTMLElement>('[data-line]') : null;
  const line = Number(row?.dataset.line);

  return Number.isInteger(line) ? line : undefined;
}

export type FileEditing = ReturnType<typeof useFileEditing>;
