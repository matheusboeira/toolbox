type Pending = { resolve: (result: unknown) => void; reject: (error: Error) => void };

type Incoming = {
  id?: number;
  method?: string;
  params?: unknown;
  sessionId?: string;
  result?: unknown;
  error?: { message: string };
};

export type CdpEvent = { method: string; params: unknown; sessionId: string | undefined };

export type CdpClient = {
  call: (method: string, params?: object, sessionId?: string) => Promise<unknown>;
  receive: (text: string) => void;
  failAll: (reason: string) => void;
};

/**
 * Pairs each answer with its call by `id`; messages without an `id` are events.
 */
export function createCdpClient(send: (text: string) => Promise<void>, onEvent: (event: CdpEvent) => void): CdpClient {
  const pending = new Map<number, Pending>();
  let lastId = 0;

  function call(method: string, params: object = {}, sessionId?: string): Promise<unknown> {
    lastId += 1;
    const id = lastId;

    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      send(JSON.stringify({ id, method, params, sessionId })).catch((error: unknown) => {
        pending.delete(id);
        reject(new Error(String(error)));
      });
    });
  }

  function receive(text: string) {
    const message = JSON.parse(text) as Incoming;

    if (message.id === undefined) {
      if (message.method !== undefined) {
        onEvent({ method: message.method, params: message.params, sessionId: message.sessionId });
      }
      return;
    }

    const waiting = pending.get(message.id);

    pending.delete(message.id);
    if (message.error !== undefined) waiting?.reject(new Error(message.error.message));
    else waiting?.resolve(message.result);
  }

  function failAll(reason: string) {
    for (const waiting of pending.values()) waiting.reject(new Error(reason));
    pending.clear();
  }

  return { call, receive, failAll };
}
