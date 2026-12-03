import { useState } from 'react';
import { toast } from 'sonner';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { coveringRange, editAt, hasChanges, type LineRange, rangeOf, rangeText } from './line-edit.ts';
import { toastWithReload } from './reload-toast.ts';
import type { LineEditing } from './SourceView.tsx';
import type { Source } from './scripts.ts';

/**
 * `isBlock` picks the many-line editor; a one-line edit switches to it when a line is added.
 */
export type Editing = { range: LineRange; text: string; isBlock: boolean };

type Outcome = 'edited' | 'restored';

export function useBlockEditing(source: Source, lineEditing: LineEditing) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState<Editing>();
  const [menuRange, setMenuRange] = useState<LineRange>();
  const edits = [...lineEditing.lineEdits.values()];
  const menuEdit = menuRange === undefined ? undefined : editAt(edits, source.url, menuRange.first);
  const restorable = menuEdit !== undefined && hasChanges(menuEdit) ? menuEdit : undefined;

  function start(range: LineRange) {
    const covering = coveringRange(edits, source.url, range);

    setEditing({
      range: covering,
      text: rangeText(source.lines, edits, source.url, covering),
      isBlock: covering.last > covering.first,
    });
  }

  function save(range: LineRange, text: string, outcome: Outcome) {
    lineEditing
      .editBlock(source.url, range, text)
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
    menuRange,
    restorable,
    isUnderEditor: (line: number) => editing !== undefined && line > editing.range.first && line <= editing.range.last,
    openMenu: (target: EventTarget | null) => setMenuRange(selectedRange(target)),
    start,
    startAt: (target: EventTarget | null) => {
      const line = target instanceof Node ? lineOf(target) : undefined;
      const isOnButton = target instanceof Element && target.closest('button') !== null;

      if (line !== undefined && !isOnButton) start({ first: line, last: line });
    },
    submit: (text: string) => editing !== undefined && save(editing.range, text, 'edited'),
    expand: (text: string) => editing !== undefined && setEditing({ ...editing, text: `${text}\n`, isBlock: true }),
    cancel: () => setEditing(undefined),
    restore: () => {
      if (restorable === undefined) return;
      save(rangeOf(restorable), restorable.savedLines.filter((line) => line !== null).join('\n'), 'restored');
    },
  };
}

const lineOf = (node: Node | null): number | undefined => {
  const element = node instanceof Element ? node : node?.parentElement;
  const line = Number(element?.closest<HTMLElement>('[data-line]')?.dataset.line);

  return Number.isInteger(line) ? line : undefined;
};

/**
 * Selected text spanning lines picks them all; otherwise the line under the pointer.
 */
function selectedRange(target: EventTarget | null): LineRange | undefined {
  const selection = window.getSelection();
  const anchor = selection?.isCollapsed === false ? lineOf(selection.anchorNode) : undefined;
  const focus = selection?.isCollapsed === false ? lineOf(selection.focusNode) : undefined;
  const pointed = target instanceof Node ? lineOf(target) : undefined;

  if (anchor !== undefined && focus !== undefined)
    return { first: Math.min(anchor, focus), last: Math.max(anchor, focus) };
  return pointed === undefined ? undefined : { first: pointed, last: pointed };
}

export type BlockEditing = ReturnType<typeof useBlockEditing>;
