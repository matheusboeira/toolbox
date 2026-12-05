import { Copy, FolderOpen, OctagonX } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { toast } from 'sonner';
import { endProcess, type ProcessInfo } from '@/api/ports.ts';
import { Button } from '@/components/ui/button.tsx';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog.tsx';
import { LOCALE } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes, formatRelative } from '@/lib/format.ts';
import { copyToClipboard } from '../debugger/CopyMenu.tsx';
import { openFileWith } from '../search/go-to-file.ts';
import { ProcessTile } from './ProcessTile.tsx';
import { isSystemProcess, type PortRow, type ProcessPort, processPorts } from './port-rows.ts';

const REVEAL_OPENER = { id: 'reveal', labelKey: 'reveal' } as const;

type ProcessDetailsProps = {
  row: PortRow | undefined;
  rows: PortRow[];
  processes: readonly ProcessInfo[];
  onEnded: () => void;
};

export function ProcessDetails({ row, rows, processes, onEnded }: ProcessDetailsProps) {
  const { t } = useTranslation();

  return (
    <section
      aria-label={t('ports.details')}
      className="flex min-h-0 flex-col overflow-y-auto rounded-xl border bg-card"
    >
      {row === undefined ? (
        <p className="p-10 text-center text-muted-foreground text-sm">{t('ports.pickOne')}</p>
      ) : (
        <ProcessCard
          pid={row.pid}
          process={row.process}
          ports={processPorts(rows, row.pid)}
          parent={processes.find((process) => process.pid === row.process?.parentPid)}
          onEnded={onEnded}
        />
      )}
    </section>
  );
}

type ProcessCardProps = {
  pid: number;
  process: ProcessInfo | undefined;
  ports: ProcessPort[];
  parent: ProcessInfo | undefined;
  onEnded: () => void;
};

function ProcessCard({ pid, process, ports, parent, onEnded }: ProcessCardProps) {
  const { t } = useTranslation();
  const name = process?.name ?? t('ports.systemProcess');
  const started = process?.startedMs ?? undefined;
  const subtitle =
    started === undefined
      ? t('ports.pidOnly', { pid: String(pid) })
      : t('ports.pidStarted', { pid: String(pid), started: formatRelative(started, Date.now(), LOCALE) });

  return (
    <div className="flex flex-col gap-5 p-5">
      <header className="flex min-w-0 items-center gap-3">
        <ProcessTile name={name} className="size-10 text-xs" />
        <div className="flex min-w-0 flex-col">
          <h2 className="truncate font-semibold text-base">{name}</h2>
          <span className="truncate text-muted-foreground text-xs">{subtitle}</span>
        </div>
      </header>
      <ProcessFacts process={process} parent={parent} />
      <PortChips ports={ports} />
      <ProcessActions pid={pid} name={name} path={process?.path ?? undefined} ports={ports} onEnded={onEnded} />
    </div>
  );
}

function ProcessFacts({ process, parent }: { process: ProcessInfo | undefined; parent: ProcessInfo | undefined }) {
  const { t } = useTranslation();
  const path = process?.path ?? undefined;
  const memory = process?.memoryBytes ?? undefined;

  return (
    <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2.5 text-sm">
      <Fact label={t('ports.facts.path')}>
        {path === undefined ? (
          <span className="text-muted-foreground">{t('ports.noPath')}</span>
        ) : (
          <span className="block truncate font-mono text-xs" title={path}>
            {path}
          </span>
        )}
      </Fact>
      {memory !== undefined && <Fact label={t('ports.facts.memory')}>{formatBytes(memory)}</Fact>}
      {parent !== undefined && (
        <Fact label={t('ports.facts.parent')}>
          {t('ports.facts.parentValue', { name: parent.name, pid: String(parent.pid) })}
        </Fact>
      )}
    </dl>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 truncate">{children}</dd>
    </>
  );
}

function PortChips({ ports }: { ports: ProcessPort[] }) {
  const { t } = useTranslation();

  return (
    <div className="flex flex-col gap-2">
      <h3 className="text-muted-foreground text-xs">{t('ports.processPorts')}</h3>
      <ul className="flex flex-wrap gap-1.5">
        {ports.map(({ protocol, port }) => (
          <li key={`${protocol}:${port}`} className="rounded-md bg-muted px-2 py-0.5 font-mono text-xs">
            {`${t(`ports.protocols.${protocol}`)} ${port}`}
          </li>
        ))}
      </ul>
    </div>
  );
}

type ProcessActionsProps = {
  pid: number;
  name: string;
  path: string | undefined;
  ports: ProcessPort[];
  onEnded: () => void;
};

function ProcessActions({ pid, name, path, ports, onEnded }: ProcessActionsProps) {
  const { t } = useTranslation();
  const [isConfirming, setIsConfirming] = useState(false);

  return (
    <div className="flex flex-wrap gap-2">
      <Button variant="destructive" disabled={isSystemProcess(pid)} onClick={() => setIsConfirming(true)}>
        <OctagonX aria-hidden />
        {t('ports.end')}
      </Button>
      <Button
        variant="outline"
        disabled={path === undefined}
        onClick={() => path !== undefined && openFileWith(REVEAL_OPENER, path, undefined)}
      >
        <FolderOpen aria-hidden />
        {t('ports.reveal')}
      </Button>
      <Button variant="outline" onClick={() => copyToClipboard(String(pid))}>
        <Copy aria-hidden />
        {t('ports.copyPid')}
      </Button>
      <EndProcessDialog
        pid={pid}
        name={name}
        ports={ports}
        isOpen={isConfirming}
        onOpenChange={setIsConfirming}
        onEnded={onEnded}
      />
    </div>
  );
}

type EndProcessDialogProps = Omit<ProcessActionsProps, 'path'> & {
  isOpen: boolean;
  onOpenChange: (isOpen: boolean) => void;
};

function EndProcessDialog({ pid, name, ports, isOpen, onOpenChange, onEnded }: EndProcessDialogProps) {
  const { t, errorText } = useTranslation();
  const portList = ports.map(({ protocol, port }) => `${t(`ports.protocols.${protocol}`)} ${port}`).join(', ');

  function end() {
    onOpenChange(false);
    endProcess(pid)
      .then(() => toast.success(t('ports.ended', { name })))
      .catch((error: unknown) => toast.error(t('ports.endFailed', { name }), { description: errorText(error) }))
      .finally(onEnded);
  }

  return (
    <Dialog open={isOpen} onOpenChange={onOpenChange}>
      <DialogContent showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>{t('ports.confirm.title', { name })}</DialogTitle>
          <DialogDescription>
            {t('ports.confirm.description', { count: ports.length, pid: String(pid), ports: portList })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <DialogClose asChild>
            <Button variant="outline">{t('ports.confirm.cancel')}</Button>
          </DialogClose>
          <Button variant="destructive" onClick={end}>
            {t('ports.end')}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
