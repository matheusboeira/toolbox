import { useRef, useState } from 'react';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { showCommandFailure } from './command-failure.ts';
import {
  hasReadableBody,
  isPageLoad,
  NETWORK_METHODS,
  type NetworkEvent,
  type NetworkRequest,
  type NetworkSpeed,
  type RequestSent,
  replayExpression,
  SPEED_CONDITIONS,
  withNetworkEvents,
} from './network-requests.ts';

const NETWORK_FLUSH_MILLISECONDS = 150;

const IS_KEPT_ON_LOAD_KEY = 'toolbox.debugger.network.isKeptOnLoad';

type Call = (method: string, params?: object) => Promise<unknown>;

type ReplayWait = { url: string; method: string; requestId: string | undefined; resolve: (requestId: string) => void };

const isNetworkMethod = (method: string): method is (typeof NETWORK_METHODS)[number] =>
  NETWORK_METHODS.some((known) => known === method);

/**
 * Events arrive in bursts while a page loads, so they are applied in batches rather than one render each.
 */
export function useNetwork(call: Call) {
  const [requests, setRequests] = useState<ReadonlyMap<string, NetworkRequest>>(new Map());
  const [replayedIds, setReplayedIds] = useState<ReadonlySet<string>>(new Set());
  const [isKeptOnLoad, setIsKeptOnLoad] = useState(() => readStored(IS_KEPT_ON_LOAD_KEY) === 'true');
  const isKept = useRef(isKeptOnLoad);
  const targetId = useRef<string>(undefined);
  const pending = useRef<NetworkEvent[]>([]);
  const flushTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const replayWait = useRef<ReplayWait>(undefined);
  const [speed, setSpeed] = useState<NetworkSpeed>('full');

  function queue(event: NetworkEvent) {
    pending.current.push(event);
    if (flushTimer.current !== undefined) return;

    flushTimer.current = setTimeout(() => {
      const batch = pending.current;

      flushTimer.current = undefined;
      pending.current = [];
      setRequests((current) => withNetworkEvents(current, batch));
      resolveReplay();
    }, NETWORK_FLUSH_MILLISECONDS);
  }

  /**
   * Tells whether the event starts a load of the page.
   */
  function receive(method: string, params: unknown): boolean {
    if (!isNetworkMethod(method)) return false;

    const event = { method, params } as NetworkEvent;
    const isReload = method === 'Network.requestWillBeSent' && isPageLoad(params as RequestSent, targetId.current);

    if (isReload && !isKept.current) queue({ method: 'cleared' });
    if (method === 'Network.requestWillBeSent') noticeReplay(params as RequestSent);
    queue(event);
    return isReload;
  }

  /**
   * shortcut: the replay is the next request to the same URL with the same method, so a page polling that address
   * may be taken for it; tag the request if that turns up.
   */
  function noticeReplay({ requestId, request }: RequestSent) {
    const wait = replayWait.current;

    if (wait?.requestId === undefined && wait?.url === request.url && wait.method === request.method) {
      wait.requestId = requestId;
    }
  }

  function resolveReplay() {
    const requestId = replayWait.current?.requestId;
    if (requestId === undefined) return;

    replayWait.current?.resolve(requestId);
    replayWait.current = undefined;
    setReplayedIds((current) => new Set(current).add(requestId));
  }

  /**
   * Resolves with the new request's id once it is in the list.
   */
  function replay(request: NetworkRequest, body: string | undefined): Promise<string> {
    return new Promise((resolve, reject) => {
      replayWait.current = { url: request.url, method: request.method, requestId: undefined, resolve };
      call('Runtime.evaluate', { expression: replayExpression(request, body) }).catch((error: unknown) => {
        replayWait.current = undefined;
        reject(error);
      });
    });
  }

  function watch(watchedTargetId: string | undefined) {
    targetId.current = watchedTargetId;
    queue({ method: 'cleared' });
  }

  function keepOnLoad(isOn: boolean) {
    isKept.current = isOn;
    setIsKeptOnLoad(isOn);
    writeStored(IS_KEPT_ON_LOAD_KEY, String(isOn));
  }

  async function postData(request: NetworkRequest): Promise<string | undefined> {
    if (request.postData !== undefined || !request.hasPostData) return request.postData;

    const posted = (await call('Network.getRequestPostData', { requestId: request.requestId })) as {
      postData: string;
    };
    return posted.postData;
  }

  /**
   * Undefined for images, fonts, scripts and anything that came back as bytes rather than text.
   */
  async function responseBody(request: NetworkRequest): Promise<string | undefined> {
    if (!hasReadableBody(request)) return undefined;

    const { body, base64Encoded } = (await call('Network.getResponseBody', { requestId: request.requestId })) as {
      body: string;
      base64Encoded: boolean;
    };
    return base64Encoded ? undefined : body;
  }

  /**
   * Not kept between sessions: a page still slowed down the next day would look broken.
   */
  async function changeSpeed(next: NetworkSpeed) {
    await call('Network.emulateNetworkConditions', SPEED_CONDITIONS[next]);
    setSpeed(next);
  }

  return {
    requests,
    speed,
    changeSpeed: (next: NetworkSpeed) => void changeSpeed(next).catch(showCommandFailure),
    applySpeed: () =>
      speed === 'full' ? Promise.resolve() : call('Network.emulateNetworkConditions', SPEED_CONDITIONS[speed]),
    replayedIds,
    receive,
    watch,
    clear: () => queue({ method: 'cleared' }),
    isKeptOnLoad,
    keepOnLoad,
    postData,
    responseBody,
    replay,
  };
}

export type NetworkState = ReturnType<typeof useNetwork>;
