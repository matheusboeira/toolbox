import { cn } from 'cn';
import { useEffect, useRef } from 'react';
import { VList, type VListHandle } from 'virtua';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ProcessTile } from './ProcessTile.tsx';
import { isLocalOnly, knownPortName, type PortRow } from './port-rows.ts';

const COLUMNS = 'grid grid-cols-[6rem_12rem_minmax(0,1fr)_4.5rem_4.5rem] items-center gap-3';

const COLUMN_KEYS = ['port', 'address', 'process', 'protocol', 'pid'] as const;

type PortListProps = {
  rows: PortRow[];
  selectedKey: string | undefined;
  message: string | undefined;
  onSelect: (row: PortRow) => void;
};

export function PortList({ rows, selectedKey, message, onSelect }: PortListProps) {
  const { t } = useTranslation();
  const listRef = useRef<VListHandle>(null);
  const selectedIndex = rows.findIndex((row) => row.key === selectedKey);

  useEffect(() => {
    if (selectedIndex >= 0) listRef.current?.scrollToIndex(selectedIndex, { align: 'nearest' });
  }, [selectedIndex]);

  return (
    <section aria-label={t('ports.list')} className="flex min-h-0 flex-col overflow-hidden rounded-xl border bg-card">
      <div className={cn(COLUMNS, 'h-9 shrink-0 border-b px-5 text-muted-foreground text-xs')}>
        {COLUMN_KEYS.map((column) => (
          <span key={column} className={cn('truncate', column === 'pid' && 'text-right')}>
            {t(`ports.columns.${column}`)}
          </span>
        ))}
      </div>
      {message === undefined ? (
        <VList ref={listRef} className="flex-1 p-1.5" aria-label={t('ports.list')}>
          {rows.map((row) => (
            <PortRowView key={row.key} row={row} isSelected={row.key === selectedKey} onSelect={() => onSelect(row)} />
          ))}
        </VList>
      ) : (
        <p className="p-10 text-center text-muted-foreground text-sm">{message}</p>
      )}
    </section>
  );
}

type PortRowViewProps = { row: PortRow; isSelected: boolean; onSelect: () => void };

function PortRowView({ row, isSelected, onSelect }: PortRowViewProps) {
  const { t } = useTranslation();
  const name = row.process?.name ?? t('ports.systemProcess');
  const path = row.process?.path;

  return (
    <button
      type="button"
      onClick={onSelect}
      aria-current={isSelected || undefined}
      className={cn(
        COLUMNS,
        'min-h-12 w-full rounded-lg px-3.5 py-1 text-left',
        isSelected ? 'bg-selected' : 'hover:bg-accent',
      )}
    >
      <span className="flex min-w-0 flex-col">
        <span className="font-mono font-semibold text-[15px] tabular-nums">{row.localPort}</span>
        <span className="truncate text-muted-foreground text-xs">{knownPortName(row.localPort)}</span>
      </span>
      <PortAddress row={row} />
      <span className="flex min-w-0 items-center gap-2.5">
        <ProcessTile name={name} />
        <span className="flex min-w-0 flex-col">
          <span className="truncate">{name}</span>
          {path != null && (
            <span className="truncate text-muted-foreground text-xs" title={path}>
              {path}
            </span>
          )}
        </span>
      </span>
      <span className="justify-self-start rounded-md bg-muted px-1.5 font-medium text-muted-foreground text-xs">
        {t(`ports.protocols.${row.protocol}`)}
      </span>
      <span className="text-right font-mono text-muted-foreground text-xs tabular-nums">{row.pid}</span>
    </button>
  );
}

function PortAddress({ row }: { row: PortRow }) {
  const { t } = useTranslation();
  const addresses = row.addresses.join(', ');

  if (row.state !== 'listening') {
    const remote = `${row.remoteAddress ?? ''}:${row.remotePort ?? ''}`;

    return (
      <span className="flex min-w-0 flex-col font-mono text-muted-foreground text-xs" title={addresses}>
        <span className="truncate">{addresses}</span>
        <span className="truncate font-sans" title={remote}>
          {t(`ports.states.${row.state}`, { address: remote })}
        </span>
      </span>
    );
  }

  const isLocal = isLocalOnly(row.addresses);
  return (
    <span className="flex min-w-0 flex-col font-mono text-muted-foreground text-xs" title={addresses}>
      <span className="truncate">{addresses}</span>
      <span className={cn('truncate font-sans', !isLocal && 'text-paused')}>
        {t(isLocal ? 'ports.localOnly' : 'ports.network')}
      </span>
    </span>
  );
}
