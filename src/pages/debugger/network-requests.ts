export const MAX_REQUESTS = 1000;

const FETCH_TYPES = ['Fetch', 'XHR'];

const BODY_TYPES = ['Fetch', 'XHR', 'Document'];

const FIRST_ERROR_STATUS = 400;

const FIRST_SERVER_ERROR_STATUS = 500;

const LAST_SERVER_ERROR_STATUS = 599;

export const STATUS_FILTERS = ['all', 'failed', 'client', 'server'] as const;

const STATUS_MATCHES: Readonly<Record<StatusFilter, (request: NetworkRequest) => boolean>> = {
  all: () => true,
  failed: (request) => isFailed(request),
  client: ({ status = 0 }) => status >= FIRST_ERROR_STATUS && status < FIRST_SERVER_ERROR_STATUS,
  server: ({ status = 0 }) => status >= FIRST_SERVER_ERROR_STATUS && status <= LAST_SERVER_ERROR_STATUS,
};

export const NETWORK_SPEEDS = ['full', 'fast4g', 'fast3g', 'slow3g', 'offline'] as const;

const KILOBIT_BYTES = 1024 / 8;

/**
 * What `Network.emulateNetworkConditions` takes: latency in milliseconds, throughput in bytes per second, -1 for no
 * limit. The 3G presets are the browser's own.
 */
export const SPEED_CONDITIONS: Readonly<Record<NetworkSpeed, object>> = {
  full: { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 },
  fast4g: {
    offline: false,
    latency: 60,
    downloadThroughput: 9000 * KILOBIT_BYTES,
    uploadThroughput: 1500 * KILOBIT_BYTES,
  },
  fast3g: {
    offline: false,
    latency: 562.5,
    downloadThroughput: 1440 * KILOBIT_BYTES,
    uploadThroughput: 675 * KILOBIT_BYTES,
  },
  slow3g: {
    offline: false,
    latency: 2000,
    downloadThroughput: 500 * KILOBIT_BYTES,
    uploadThroughput: 500 * KILOBIT_BYTES,
  },
  offline: { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 },
};

/**
 * Added to the address of what the Toolbox fetches through the page (source maps): the browser does not send a
 * fragment, and reports it apart, so those requests can be told from the page's own.
 */
export const TOOLBOX_FRAGMENT = 'toolbox-internal';

/**
 * Times are the browser's own clock, in seconds; sizes are bytes as they came over the wire.
 */
export type NetworkRequest = {
  requestId: string;
  method: string;
  url: string;
  resourceType: string;
  startedAt: number;
  requestHeaders: Readonly<Record<string, string>>;
  postData: string | undefined;
  hasPostData: boolean;
  status: number | undefined;
  statusText: string;
  responseHeaders: Readonly<Record<string, string>>;
  mimeType: string;
  finishedAt: number | undefined;
  encodedBytes: number | undefined;
  failure: string | undefined;
  isFromToolbox: boolean;
  /**
   * Seconds since 1970, from the wall clock, for exports; `startedAt` is the browser's own clock.
   */
  sentAt: number | undefined;
};

export type RequestSent = {
  requestId: string;
  loaderId: string;
  frameId?: string;
  timestamp: number;
  wallTime?: number;
  type?: string;
  request: {
    url: string;
    urlFragment?: string;
    method: string;
    headers: Record<string, string>;
    postData?: string;
    hasPostData?: boolean;
  };
};

export type ResponseReceived = {
  requestId: string;
  type: string;
  response: { status: number; statusText: string; headers: Record<string, string>; mimeType: string };
};

export type LoadingFinished = { requestId: string; timestamp: number; encodedDataLength: number };

export type LoadingFailed = { requestId: string; timestamp: number; errorText: string; canceled?: boolean };

export type NetworkEvent =
  | { method: 'Network.requestWillBeSent'; params: RequestSent }
  | { method: 'Network.responseReceived'; params: ResponseReceived }
  | { method: 'Network.loadingFinished'; params: LoadingFinished }
  | { method: 'Network.loadingFailed'; params: LoadingFailed }
  | { method: 'cleared' };

export const NETWORK_METHODS = [
  'Network.requestWillBeSent',
  'Network.responseReceived',
  'Network.loadingFinished',
  'Network.loadingFailed',
] as const;

type Requests = ReadonlyMap<string, NetworkRequest>;

/**
 * A redirect sends the same request id again: the request starts over at the new address. Past MAX_REQUESTS, the
 * oldest leave first.
 */
export function withNetworkEvents(current: Requests, events: readonly NetworkEvent[]): Requests {
  const next = new Map(current);

  for (const event of events) applyEvent(next, event);
  for (const requestId of next.keys()) {
    if (next.size <= MAX_REQUESTS) break;
    next.delete(requestId);
  }
  return next;
}

function applyEvent(requests: Map<string, NetworkRequest>, event: NetworkEvent) {
  if (event.method === 'cleared') {
    requests.clear();
    return;
  }
  if (event.method === 'Network.requestWillBeSent') {
    requests.delete(event.params.requestId);
    requests.set(event.params.requestId, sentRequest(event.params));
    return;
  }

  const request = requests.get(event.params.requestId);
  if (request !== undefined) requests.set(request.requestId, { ...request, ...updateOf(event) });
}

type RequestUpdate = Exclude<NetworkEvent, { method: 'cleared' | 'Network.requestWillBeSent' }>;

function updateOf(event: RequestUpdate): Partial<NetworkRequest> {
  switch (event.method) {
    case 'Network.responseReceived': {
      const { type, response } = event.params;
      return {
        resourceType: type,
        status: response.status,
        statusText: response.statusText,
        responseHeaders: response.headers,
        mimeType: response.mimeType,
      };
    }
    case 'Network.loadingFinished':
      return { finishedAt: event.params.timestamp, encodedBytes: event.params.encodedDataLength };
    case 'Network.loadingFailed':
      return { finishedAt: event.params.timestamp, failure: event.params.errorText };
  }
}

function sentRequest({ requestId, timestamp, wallTime, type, request }: RequestSent): NetworkRequest {
  return {
    requestId,
    method: request.method,
    url: request.url,
    resourceType: type ?? 'Other',
    startedAt: timestamp,
    requestHeaders: request.headers,
    postData: request.postData,
    hasPostData: request.hasPostData === true || request.postData !== undefined,
    status: undefined,
    statusText: '',
    responseHeaders: {},
    mimeType: '',
    finishedAt: undefined,
    encodedBytes: undefined,
    failure: undefined,
    isFromToolbox: request.urlFragment === `#${TOOLBOX_FRAGMENT}`,
    sentAt: wallTime,
  };
}

/**
 * The tab's top frame has the tab's own id, so its document request is the page loading again.
 */
export const isPageLoad = ({ type, frameId }: RequestSent, targetId: string | undefined): boolean =>
  type === 'Document' && frameId !== undefined && frameId === targetId;

export type RequestView = { isEveryTypeShown: boolean; isToolboxShown: boolean; status: StatusFilter };

/**
 * Every filter but the text, so the bodies searched are only those of requests that could be shown.
 */
export const viewedRequests = (requests: Requests, view: RequestView): NetworkRequest[] =>
  [...requests.values()].filter(
    (request) =>
      (view.isToolboxShown || !request.isFromToolbox) &&
      (view.isEveryTypeShown || FETCH_TYPES.includes(request.resourceType)) &&
      STATUS_MATCHES[view.status](request),
  );

/**
 * `bodyMatches` are the requests whose body holds the text, when bodies are searched too.
 */
export function textMatches(
  requests: readonly NetworkRequest[],
  filter: string,
  bodyMatches: ReadonlySet<string>,
): NetworkRequest[] {
  const needle = filter.trim().toLowerCase();

  return requests.filter((request) => request.url.toLowerCase().includes(needle) || bodyMatches.has(request.requestId));
}

export const isFailed = (request: NetworkRequest): boolean =>
  request.failure !== undefined || (request.status ?? 0) >= FIRST_ERROR_STATUS;

export const isPending = (request: NetworkRequest): boolean => request.finishedAt === undefined;

export const hasReadableBody = (request: NetworkRequest): boolean => BODY_TYPES.includes(request.resourceType);

export function durationMilliseconds(request: NetworkRequest): number | undefined {
  return request.finishedAt === undefined ? undefined : Math.round((request.finishedAt - request.startedAt) * 1000);
}

/**
 * The last part of the path with its query, as the browser's own network panel names a request.
 */
export function requestName(url: string): string {
  const parsed = URL.parse(url);
  if (parsed === null) return url;

  const name = parsed.pathname.split('/').findLast((part) => part !== '') ?? parsed.host;
  return `${name}${parsed.search}`;
}

export function requestPath(url: string): string {
  const parsed = URL.parse(url);

  return parsed === null ? url : `${parsed.pathname}${parsed.search}`;
}

export function prettyBody(text: string): { text: string; isJson: boolean } {
  try {
    return { text: JSON.stringify(JSON.parse(text), null, 2), isJson: true };
  } catch {
    return { text, isJson: false };
  }
}

/**
 * Runs in the page, so its cookies and session go along; the browser itself drops headers a page may not set
 * (`Cookie`, `Host`, `Content-Length`…). A failure shows in the request list, so the page only logs it.
 */
export function replayExpression(request: NetworkRequest, body: string | undefined): string {
  const headers = Object.fromEntries(Object.entries(request.requestHeaders).filter(([name]) => !name.startsWith(':')));
  const init = { method: request.method, headers, body, credentials: 'include' };

  return `fetch(${JSON.stringify(request.url)}, ${JSON.stringify(init)}).catch((error) => console.warn(error))`;
}

export type StatusFilter = (typeof STATUS_FILTERS)[number];

export type NetworkSpeed = (typeof NETWORK_SPEEDS)[number];
