import { describe, expect, it } from 'vitest';
import type { PortsSnapshot, Socket } from '@/api/ports.ts';
import { isLocalOnly, knownPortName, portRows, processPorts, viewCounts } from './port-rows.ts';

const socket = (fields: Partial<Socket>): Socket => ({
  protocol: 'tcp',
  state: 'listening',
  localAddress: '127.0.0.1',
  localPort: 5173,
  remoteAddress: null,
  remotePort: null,
  pid: 100,
  ...fields,
});

const process = (pid: number, name: string) => ({
  pid,
  name,
  parentPid: 1,
  path: null,
  memoryBytes: null,
  startedMs: null,
});

const SNAPSHOT: PortsSnapshot = {
  sockets: [
    socket({ localPort: 5173, localAddress: '127.0.0.1' }),
    socket({ localPort: 5173, localAddress: '::1' }),
    socket({ localPort: 3000, localAddress: '0.0.0.0', pid: 200 }),
    socket({ localPort: 3000, protocol: 'udp', localAddress: '0.0.0.0', pid: 200 }),
    socket({ localPort: 51000, state: 'connected', remoteAddress: '142.250.1.1', remotePort: 443, pid: 300 }),
  ],
  processes: [process(100, 'node.exe'), process(200, 'api.exe'), process(300, 'msedge.exe')],
};

describe('portRows', () => {
  it('lists listening ports by number, one row per process and protocol, with every address', () => {
    const rows = portRows(SNAPSHOT, 'listening', '');

    expect(rows.map((row) => [row.localPort, row.protocol, row.process?.name])).toEqual([
      [3000, 'tcp', 'api.exe'],
      [3000, 'udp', 'api.exe'],
      [5173, 'tcp', 'node.exe'],
    ]);
    expect(rows[2]?.addresses).toEqual(['127.0.0.1', '::1']);
  });

  it('adds connections in the every-connection view', () => {
    expect(portRows(SNAPSHOT, 'all', '').map((row) => row.localPort)).toContain(51000);
    expect(viewCounts(SNAPSHOT)).toEqual({ listening: 3, all: 4 });
  });

  it('filters by port, pid, process name or the known name of the port', () => {
    expect(portRows(SNAPSHOT, 'listening', '517').map((row) => row.pid)).toEqual([100]);
    expect(portRows(SNAPSHOT, 'listening', '200').map((row) => row.localPort)).toEqual([3000, 3000]);
    expect(portRows(SNAPSHOT, 'listening', 'NODE.EXE').map((row) => row.localPort)).toEqual([5173]);
    expect(portRows(SNAPSHOT, 'listening', 'vite').map((row) => row.localPort)).toEqual([5173]);
  });
});

describe('isLocalOnly', () => {
  it('is true only when every address is a loopback one', () => {
    expect(isLocalOnly(['127.0.0.1', '::1'])).toBe(true);
    expect(isLocalOnly(['127.0.0.1', '0.0.0.0'])).toBe(false);
  });
});

describe('knownPortName', () => {
  it('names the ports a developer meets every day', () => {
    expect(knownPortName(5432)).toBe('PostgreSQL');
    expect(knownPortName(51000)).toBeUndefined();
  });
});

describe('processPorts', () => {
  it('gives each port of a process once, in order', () => {
    expect(processPorts(portRows(SNAPSHOT, 'all', ''), 200)).toEqual([
      { protocol: 'tcp', port: 3000 },
      { protocol: 'udp', port: 3000 },
    ]);
  });
});
