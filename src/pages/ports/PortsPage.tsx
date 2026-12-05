import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { useIsPageActive } from '@/components/page-activity.ts';
import { SearchInput } from '@/components/SearchInput.tsx';
import { ToolButton } from '@/components/ToolButton.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PortList } from './PortList.tsx';
import { ProcessDetails } from './ProcessDetails.tsx';
import { PORT_VIEWS, type PortRow, type PortView, portRows, viewCounts } from './port-rows.ts';
import { usePorts } from './usePorts.ts';

export default function PortsPage() {
  const { t, errorText } = useTranslation();
  const { snapshot, error, refresh } = usePorts(useIsPageActive());
  const [view, setView] = useState<PortView>('listening');
  const [filter, setFilter] = useState('');
  const [selectedKey, setSelectedKey] = useState<string>();

  const rows = snapshot === undefined ? [] : portRows(snapshot, view, filter);
  const selected = rows.find((row) => row.key === selectedKey) ?? rows[0];

  function listMessage(): string | undefined {
    if (error !== undefined) return errorText(error);
    if (snapshot === undefined) return t('ports.loading');
    return rows.length === 0 ? t('ports.empty') : undefined;
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex min-w-0 items-center gap-3">
        <ViewPicker view={view} counts={snapshot === undefined ? undefined : viewCounts(snapshot)} onChange={setView} />
        <SearchInput
          value={filter}
          onValueChange={setFilter}
          placeholder={t('ports.filter')}
          aria-label={t('ports.filter')}
          className="max-w-80 min-w-40"
        />
        <span className="ml-auto shrink-0 text-muted-foreground text-xs">{t('ports.autoRefresh')}</span>
        <ToolButton label={t('ports.refresh')} onClick={refresh}>
          <RefreshCw aria-hidden />
        </ToolButton>
      </div>
      <div className="grid min-h-0 flex-1 gap-4 md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <PortList
          rows={rows}
          selectedKey={selected?.key}
          message={listMessage()}
          onSelect={(row: PortRow) => setSelectedKey(row.key)}
        />
        <ProcessDetails row={selected} rows={rows} processes={snapshot?.processes ?? []} onEnded={refresh} />
      </div>
    </div>
  );
}

type ViewPickerProps = {
  view: PortView;
  counts: Readonly<Record<PortView, number>> | undefined;
  onChange: (view: PortView) => void;
};

function ViewPicker({ view, counts, onChange }: ViewPickerProps) {
  const { t } = useTranslation();

  function change(value: string) {
    const picked = PORT_VIEWS.find((option) => option === value);
    if (picked !== undefined) onChange(picked);
  }

  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      value={view}
      onValueChange={change}
      aria-label={t('ports.views.label')}
      className="shrink-0"
    >
      {PORT_VIEWS.map((option) => (
        <ToggleGroupItem key={option} value={option} className="px-3 data-[state=on]:bg-selected">
          {t(`ports.views.${option}`)}
          {counts !== undefined && <span className="text-muted-foreground tabular-nums">{counts[option]}</span>}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}
