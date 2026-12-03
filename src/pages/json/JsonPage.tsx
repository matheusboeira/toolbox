import { Braces, ChevronsDownUp, ChevronsUpDown, Copy, Minimize, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { ToolButton } from '@/components/ToolButton.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { CodeArea } from '../debugger/CodeArea.tsx';
import { copyToClipboard } from '../debugger/CopyMenu.tsx';
import { jsonErrorLine } from '../debugger/mock-script.ts';
import { prettyBody } from '../debugger/network-requests.ts';
import { JsonTree } from './JsonTree.tsx';
import { containerIds, type JsonPath, type JsonRow, jsonRows, pathId, pathText, ROOT_ID } from './json-tree.ts';

const PANEL_HEADER = 'flex h-7 items-center gap-2 text-muted-foreground text-xs';

/**
 * The pasted text lives as long as the window: the page stays mounted once opened, but nothing is saved.
 */
export default function JsonPage() {
  const { t } = useTranslation();
  const [text, setText] = useState('');
  const [openIds, setOpenIds] = useState<ReadonlySet<string>>(() => new Set([ROOT_ID]));
  const [selected, setSelected] = useState<JsonPath>([]);
  const errorLine = jsonErrorLine(text);
  const hasValue = text.trim() !== '' && errorLine === undefined;
  const value: unknown = hasValue ? JSON.parse(text) : undefined;

  function pick(row: JsonRow) {
    setSelected(row.path);
    if (row.childCount === undefined) return;

    const next = new Set(openIds);
    if (row.isOpen) next.delete(row.id);
    else next.add(row.id);
    setOpenIds(next);
  }

  return (
    <div className="grid min-h-0 flex-1 gap-4 md:grid-cols-2">
      <section aria-label={t('json.editor')} className="flex min-h-0 flex-col gap-1.5">
        <div className={PANEL_HEADER}>
          <span className="truncate">{t('json.editor')}</span>
          <div className="ml-auto flex gap-0.5">
            <ToolButton label={t('json.format')} isDisabled={!hasValue} onClick={() => setText(prettyBody(text).text)}>
              <Braces aria-hidden />
            </ToolButton>
            <ToolButton label={t('json.minify')} isDisabled={!hasValue} onClick={() => setText(JSON.stringify(value))}>
              <Minimize aria-hidden />
            </ToolButton>
            <ToolButton label={t('json.clear')} isDisabled={text === ''} onClick={() => setText('')}>
              <Trash2 aria-hidden />
            </ToolButton>
          </div>
        </div>
        <CodeArea
          value={text}
          onChange={setText}
          label={t('json.editor')}
          language="json"
          errorLine={errorLine}
          isExpanded
        />
        <JsonStatus text={text} errorLine={errorLine} />
      </section>
      <section aria-label={t('json.tree.title')} className="flex min-h-0 flex-col gap-1.5">
        <div className={PANEL_HEADER}>
          <code className="truncate font-mono" title={pathText(selected)}>
            {pathText(selected)}
          </code>
          <div className="ml-auto flex gap-0.5">
            <ToolButton
              label={t('json.tree.copyPath')}
              isDisabled={!hasValue}
              onClick={() => copyToClipboard(pathText(selected))}
            >
              <Copy aria-hidden />
            </ToolButton>
            <ToolButton
              label={t('json.tree.expandAll')}
              isDisabled={!hasValue}
              onClick={() => setOpenIds(new Set(containerIds(value)))}
            >
              <ChevronsUpDown aria-hidden />
            </ToolButton>
            <ToolButton
              label={t('json.tree.collapseAll')}
              isDisabled={!hasValue}
              onClick={() => setOpenIds(new Set([ROOT_ID]))}
            >
              <ChevronsDownUp aria-hidden />
            </ToolButton>
          </div>
        </div>
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border bg-card">
          {hasValue ? (
            <JsonTree rows={jsonRows(value, openIds)} selectedId={pathId(selected)} onPick={pick} />
          ) : (
            <p className="m-auto px-4 text-center text-muted-foreground text-sm">{t('json.tree.empty')}</p>
          )}
        </div>
      </section>
    </div>
  );
}

function JsonStatus({ text, errorLine }: { text: string; errorLine: number | undefined }) {
  const { t } = useTranslation();
  if (errorLine !== undefined)
    return <p className="text-destructive text-xs">{t('json.invalid', { line: errorLine })}</p>;
  if (text.trim() === '') return <p className="text-muted-foreground text-xs">{t('json.paste')}</p>;

  return <p className="text-muted-foreground text-xs">{t('json.valid', { count: text.split('\n').length })}</p>;
}
