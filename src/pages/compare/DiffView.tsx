import { cn } from 'cn';
import type { Ref } from 'react';
import { VList, type VListHandle } from 'virtua';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { CompareView, DiffRow, LinePiece, LineSide } from './text-diff.ts';

const SPLIT_ROW = 'grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] divide-x';

const SIDE = 'grid grid-cols-[3rem_1.25rem_minmax(0,1fr)]';

const UNIFIED_ROW = 'grid grid-cols-[3rem_3rem_1.25rem_minmax(0,1fr)]';

const NUMBER = 'select-none pr-2 text-right text-muted-foreground';

const CHANGES = {
  removed: { row: 'bg-removed/10', sign: 'text-removed', piece: 'bg-removed/40', symbol: '−' },
  added: { row: 'bg-added/10', sign: 'text-added', piece: 'bg-added/40', symbol: '+' },
} as const;

type DiffViewProps = { rows: DiffRow[]; view: CompareView; listRef: Ref<VListHandle> };

export function DiffView({ rows, view, listRef }: DiffViewProps) {
  const { t } = useTranslation();

  return (
    <VList ref={listRef} aria-label={t('compare.result')} className="flex-1 py-2 font-mono text-xs leading-5">
      {rows.map((row) => (
        <RowView key={rowKey(row)} row={row} view={view} />
      ))}
    </VList>
  );
}

function rowKey(row: DiffRow): string {
  if (row.kind === 'fold') return row.key;
  if (row.kind === 'same') return `same-${row.leftNumber}-${row.rightNumber}`;
  return `changed-${row.left?.number ?? ''}-${row.right?.number ?? ''}`;
}

function RowView({ row, view }: { row: DiffRow; view: CompareView }) {
  const { t } = useTranslation();

  if (row.kind === 'fold') {
    return (
      <div className="bg-muted px-3 py-1 font-sans text-muted-foreground">
        {t('compare.folded', { count: row.count })}
      </div>
    );
  }
  if (row.kind === 'same') {
    const side = { number: 0, pieces: [{ text: row.text, isChanged: false }] };
    return view === 'split' ? (
      <div className={SPLIT_ROW}>
        <SideCell side={{ ...side, number: row.leftNumber }} change={undefined} />
        <SideCell side={{ ...side, number: row.rightNumber }} change={undefined} />
      </div>
    ) : (
      <UnifiedLine leftNumber={row.leftNumber} rightNumber={row.rightNumber} side={side} change={undefined} />
    );
  }
  return view === 'split' ? (
    <div className={SPLIT_ROW}>
      <SideCell side={row.left} change="removed" />
      <SideCell side={row.right} change="added" />
    </div>
  ) : (
    <UnifiedChange left={row.left} right={row.right} />
  );
}

function SideCell({ side, change }: { side: LineSide | undefined; change: Change | undefined }) {
  if (side === undefined) return <div className="bg-muted/40" />;

  const style = change === undefined ? undefined : CHANGES[change];
  return (
    <div className={cn(SIDE, style?.row)}>
      <span className={NUMBER}>{side.number}</span>
      <span className={cn('select-none', style?.sign)}>{style?.symbol}</span>
      <LineText pieces={side.pieces} change={change} />
    </div>
  );
}

function UnifiedChange({ left, right }: { left: LineSide | undefined; right: LineSide | undefined }) {
  if (left !== undefined) {
    return <UnifiedLine leftNumber={left.number} rightNumber={undefined} side={left} change="removed" />;
  }
  if (right === undefined) return null;
  return <UnifiedLine leftNumber={undefined} rightNumber={right.number} side={right} change="added" />;
}

type UnifiedLineProps = {
  leftNumber: number | undefined;
  rightNumber: number | undefined;
  side: LineSide;
  change: Change | undefined;
};

function UnifiedLine({ leftNumber, rightNumber, side, change }: UnifiedLineProps) {
  const style = change === undefined ? undefined : CHANGES[change];

  return (
    <div className={cn(UNIFIED_ROW, style?.row)}>
      <span className={NUMBER}>{leftNumber}</span>
      <span className={NUMBER}>{rightNumber}</span>
      <span className={cn('select-none', style?.sign)}>{style?.symbol}</span>
      <LineText pieces={side.pieces} change={change} />
    </div>
  );
}

function LineText({ pieces, change }: { pieces: LinePiece[]; change: Change | undefined }) {
  const pieceStyle = change === undefined ? undefined : CHANGES[change].piece;
  const starts = pieces.map((_, index) => pieces.slice(0, index).reduce((sum, piece) => sum + piece.text.length, 0));

  return (
    <span className="whitespace-pre-wrap break-all pr-3">
      {pieces.map((piece, index) =>
        piece.isChanged ? (
          <mark key={starts[index]} className={cn('rounded-sm text-foreground', pieceStyle)}>
            {piece.text}
          </mark>
        ) : (
          piece.text
        ),
      )}
    </span>
  );
}

type Change = keyof typeof CHANGES;
