import { invoke } from '@tauri-apps/api/core';

export const listPorts = (): Promise<PortsSnapshot> => invoke('list_ports');

export const endProcess = (pid: number): Promise<void> => invoke('end_process', { pid });

export type Protocol = 'tcp' | 'udp';

export type SocketState = 'listening' | 'connected' | 'closing' | 'unknown';

export type Socket = {
  protocol: Protocol;
  state: SocketState;
  localAddress: string;
  localPort: number;
  remoteAddress: string | null;
  remotePort: number | null;
  pid: number;
};

export type ProcessInfo = {
  pid: number;
  name: string;
  parentPid: number;
  path: string | null;
  memoryBytes: number | null;
  startedMs: number | null;
};

export type PortsSnapshot = { sockets: Socket[]; processes: ProcessInfo[] };
