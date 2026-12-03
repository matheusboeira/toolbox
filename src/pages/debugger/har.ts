import { durationMilliseconds, type NetworkRequest } from './network-requests.ts';

const HAR_VERSION = '1.2';

/**
 * HAR's way of saying a size or time is not known.
 */
const UNKNOWN = -1;

const MILLISECONDS_PER_SECOND = 1000;

const headerList = (headers: Readonly<Record<string, string>>) =>
  Object.entries(headers).map(([name, value]) => ({ name, value }));

function queryOf(url: string) {
  const parsed = URL.parse(url);

  return parsed === null ? [] : [...parsed.searchParams].map(([name, value]) => ({ name, value }));
}

function harRequest(request: NetworkRequest) {
  const contentType = request.requestHeaders['Content-Type'] ?? request.requestHeaders['content-type'] ?? '';

  return {
    method: request.method,
    url: request.url,
    httpVersion: '',
    headers: headerList(request.requestHeaders),
    queryString: queryOf(request.url),
    cookies: [],
    headersSize: UNKNOWN,
    bodySize: request.postData?.length ?? 0,
    ...(request.postData === undefined ? {} : { postData: { mimeType: contentType, text: request.postData } }),
  };
}

function harResponse(request: NetworkRequest, body: string | undefined) {
  return {
    status: request.status ?? 0,
    statusText: request.failure ?? request.statusText,
    httpVersion: '',
    headers: headerList(request.responseHeaders),
    cookies: [],
    content: {
      size: body?.length ?? UNKNOWN,
      mimeType: request.mimeType,
      ...(body === undefined ? {} : { text: body }),
    },
    redirectURL: '',
    headersSize: UNKNOWN,
    bodySize: request.encodedBytes ?? UNKNOWN,
  };
}

function harEntry(request: NetworkRequest, body: string | undefined) {
  const time = durationMilliseconds(request) ?? UNKNOWN;

  return {
    startedDateTime: new Date((request.sentAt ?? 0) * MILLISECONDS_PER_SECOND).toISOString(),
    time,
    request: harRequest(request),
    response: harResponse(request, body),
    cache: {},
    timings: { send: 0, wait: time, receive: 0 },
  };
}

/**
 * The requests as a HAR log, which the browser's own network panel and most HTTP tools open. `bodies` holds the
 * response bodies the browser still had, by request id.
 * shortcut: the whole time counts as waiting, as only start and end are kept; record the browser's timing if needed.
 */
export function harOf(requests: readonly NetworkRequest[], bodies: ReadonlyMap<string, string>, version: string) {
  return {
    log: {
      version: HAR_VERSION,
      creator: { name: 'Toolbox', version },
      entries: requests.map((request) => harEntry(request, bodies.get(request.requestId))),
    },
  };
}
