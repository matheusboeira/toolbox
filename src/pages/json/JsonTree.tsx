import { cn } from 'cn';
import { ChevronRight } from 'lucide-react';
import type { CSSProperties } from 'react';
import { VList } from 'virtua';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { JsonPath, JsonRow } from './json-tree.ts';

const INDENT_REM = 1;

const ROW_PADDING_REM = 0.5;

export type JsonTreeProps = { rows: readonly JsonRow[]; selectedId: string; onPick: (row: JsonRow) => void };

export function JsonTree({ rows, selectedId, onPick }: JsonTreeProps) {
  return (
    <VList className="min-h-0 flex-1 py-1 font-mono text-xs">
      {rows.map((row) => (
        <JsonTreeRow key={row.id} row={row} isSelected={row.id === selectedId} onPick={onPick} />
      ))}
    </VList>
  );
}

type JsonTreeRowProps = { row: JsonRow; isSelected: boolean; onPick: (row: JsonRow) => void };

function JsonTreeRow({ row, isSelected, onPick }: JsonTreeRowProps) {
  const isContainer = row.childCount !== undefined;
  const style: CSSProperties = { paddingLeft: `${row.path.length * INDENT_REM + ROW_PADDING_REM}rem` };

  return (
    <button
      type="button"
      aria-expanded={isContainer ? row.isOpen : undefined}
      aria-current={isSelected}
      onClick={() => onPick(row)}
      style={style}
      className={cn(
        'flex w-full items-center gap-1 py-0.5 pr-2 text-left hover:bg-accent',
        isSelected && 'bg-selected hover:bg-selected',
      )}
    >
      <ChevronRight
        aria-hidden
        className={cn(
          'size-3.5 shrink-0 text-muted-foreground',
          !isContainer && 'invisible',
          row.isOpen && 'rotate-90',
        )}
      />
      <KeyName path={row.path} />
      <ValuePreview row={row} />
    </button>
  );
}

function KeyName({ path }: { path: JsonPath }) {
  const key = path.at(-1);
  if (key === undefined) return <span className="shrink-0 text-muted-foreground">$</span>;

  return <span className="shrink-0 font-medium">{typeof key === 'number' ? `[${key}]` : key}</span>;
}

function ValuePreview({ row }: { row: JsonRow }) {
  const { t } = useTranslation();
  const text = previewText(row, t);

  return (
    <span className="truncate text-muted-foreground" title={text}>
      {text}
    </span>
  );
}

function previewText(row: JsonRow, t: ReturnType<typeof useTranslation>['t']): string {
  if (row.childCount === undefined) return JSON.stringify(row.value);

  return t(Array.isArray(row.value) ? 'json.tree.items' : 'json.tree.keys', { count: row.childCount });
}
