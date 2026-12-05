import type { PortsSnapshot, ProcessInfo, Protocol, Socket, SocketState } from '@/api/ports.ts';
import { t } from '@/i18n/translate.ts';

export const PORT_VIEWS = ['listening', 'all'] as const;

export const KNOWN_PORTS = [
  80, 135, 443, 445, 1420, 1433, 3000, 3306, 3389, 4200, 5000, 5037, 5173, 5432, 6379, 8080, 9222, 24678, 27017,
] as const;

/**
 * The pids Windows itself runs as: the idle process and the kernel, which can never be ended.
 */
const SYSTEM_PIDS: readonly number[] = [0, 4];

const LOOPBACK = /^(127\.|::1$)/;

const isKnownPort = (port: number): port is KnownPort => KNOWN_PORTS.some((known) => known === port);

export const knownPortName = (port: number): string | undefined =>
  isKnownPort(port) ? t(`ports.known.${port}`) : undefined;

export const isSystemProcess = (pid: number): boolean => SYSTEM_PIDS.includes(pid);

/**
 * A port reachable only from this computer: every address it listens on is a loopback one.
 */
export const isLocalOnly = (addresses: readonly string[]): boolean =>
  addresses.every((address) => LOOPBACK.test(address));

const rowKey = (socket: Socket): string =>
  [socket.protocol, socket.localPort, socket.pid, socket.state, socket.remoteAddress, socket.remotePort].join('|');

/**
 * One row per port a process uses: a port listened on over both IPv4 and IPv6 is one row with both addresses.
 */
function groupedRows(sockets: readonly Socket[], processes: ReadonlyMap<number, ProcessInfo>): PortRow[] {
  const rows = new Map<string, PortRow>();

  for (const socket of sockets) {
    const key = rowKey(socket);
    const row = rows.get(key);

    if (row === undefined)
      rows.set(key, { ...socket, key, addresses: [socket.localAddress], process: processes.get(socket.pid) });
    else if (!row.addresses.includes(socket.localAddress)) row.addresses.push(socket.localAddress);
  }
  return [...rows.values()];
}

function matchesFilter(row: PortRow, filter: string): boolean {
  if (filter === '') return true;

  const fields = [String(row.localPort), String(row.pid), row.process?.name, knownPortName(row.localPort)];
  return fields.some((field) => field?.toLowerCase().includes(filter));
}

const byPortThenPid = (left: PortRow, right: PortRow): number =>
  left.localPort - right.localPort || left.pid - right.pid || left.key.localeCompare(right.key);

export function portRows(snapshot: PortsSnapshot, view: PortView, filter: string): PortRow[] {
  const processes = new Map(snapshot.processes.map((process) => [process.pid, process]));
  const sockets =
    view === 'listening' ? snapshot.sockets.filter((socket) => socket.state === 'listening') : snapshot.sockets;
  const needle = filter.trim().toLowerCase();

  return groupedRows(sockets, processes)
    .filter((row) => matchesFilter(row, needle))
    .sort(byPortThenPid);
}

export function viewCounts(snapshot: PortsSnapshot): Readonly<Record<PortView, number>> {
  return {
    listening: portRows(snapshot, 'listening', '').length,
    all: portRows(snapshot, 'all', '').length,
  };
}

/**
 * The ports a process uses, each once, for its details.
 */
export function processPorts(rows: readonly PortRow[], pid: number): ProcessPort[] {
  const seen = new Map<string, ProcessPort>();

  for (const row of rows) {
    if (row.pid === pid) seen.set(`${row.protocol}:${row.localPort}`, { protocol: row.protocol, port: row.localPort });
  }
  return [...seen.values()].sort((left, right) => left.port - right.port);
}

export type PortView = (typeof PORT_VIEWS)[number];

export type KnownPort = (typeof KNOWN_PORTS)[number];

export type PortRow = {
  key: string;
  protocol: Protocol;
  state: SocketState;
  localPort: number;
  addresses: string[];
  remoteAddress: string | null;
  remotePort: number | null;
  pid: number;
  process: ProcessInfo | undefined;
};

export type ProcessPort = { protocol: Protocol; port: number };
