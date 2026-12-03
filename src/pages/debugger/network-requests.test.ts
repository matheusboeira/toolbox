import { describe, expect, it } from 'vitest';
import {
  durationMilliseconds,
  isFailed,
  isPageLoad,
  MAX_REQUESTS,
  type NetworkEvent,
  prettyBody,
  type RequestSent,
  replayExpression,
  requestName,
  type StatusFilter,
  textMatches,
  viewedRequests,
  withNetworkEvents,
} from './network-requests.ts';

const sent = (requestId: string, overrides: Partial<RequestSent> = {}): NetworkEvent => ({
  method: 'Network.requestWillBeSent',
  params: {
    requestId,
    loaderId: 'loader',
    timestamp: 10,
    type: 'Fetch',
    request: { url: `http://localhost:9090/api/${requestId}`, method: 'GET', headers: {} },
    ...overrides,
  },
});

describe('withNetworkEvents', () => {
  it('follows a request from sent to finished', () => {
    const requests = withNetworkEvents(new Map(), [
      sent('me'),
      {
        method: 'Network.responseReceived',
        params: {
          requestId: 'me',
          type: 'Fetch',
          response: { status: 401, statusText: 'Unauthorized', headers: {}, mimeType: 'application/json' },
        },
      },
      { method: 'Network.loadingFinished', params: { requestId: 'me', timestamp: 10.042, encodedDataLength: 120 } },
    ]);
    const request = requests.get('me');

    expect(request?.status).toBe(401);
    expect(request?.encodedBytes).toBe(120);
    expect(request && durationMilliseconds(request)).toBe(42);
    expect(request && isFailed(request)).toBe(true);
  });

  it('marks a request that never got an answer as failed', () => {
    const requests = withNetworkEvents(new Map(), [
      sent('me'),
      { method: 'Network.loadingFailed', params: { requestId: 'me', timestamp: 11, errorText: 'net::ERR_FAILED' } },
    ]);
    const request = requests.get('me');

    expect(request?.failure).toBe('net::ERR_FAILED');
    expect(request && isFailed(request)).toBe(true);
  });

  it('drops the oldest requests past the limit', () => {
    const events = Array.from({ length: MAX_REQUESTS + 2 }, (_, index) => sent(String(index)));
    const requests = withNetworkEvents(new Map(), events);

    expect(requests.size).toBe(MAX_REQUESTS);
    expect(requests.has('0')).toBe(false);
    expect(requests.has(String(MAX_REQUESTS + 1))).toBe(true);
  });

  it('empties the list on cleared, keeping what came after', () => {
    const requests = withNetworkEvents(new Map(), [sent('old'), { method: 'cleared' }, sent('new')]);

    expect([...requests.keys()]).toEqual(['new']);
  });
});

describe('isPageLoad', () => {
  it('is the top frame loading a document', () => {
    const load = sent('doc', { type: 'Document', frameId: 'tab' });
    const frame = sent('frame', { type: 'Document', frameId: 'iframe' });

    expect(load.method === 'Network.requestWillBeSent' && isPageLoad(load.params, 'tab')).toBe(true);
    expect(frame.method === 'Network.requestWillBeSent' && isPageLoad(frame.params, 'tab')).toBe(false);
  });
});

describe('shownRequests', () => {
  it('shows only fetch and XHR unless every type is asked, filtered by URL', () => {
    const requests = withNetworkEvents(new Map(), [
      sent('users'),
      sent('logo', { type: 'Image' }),
      sent('teams', { type: 'XHR' }),
    ]);

    const ids = (filter: string, isEveryTypeShown: boolean) =>
      textMatches(
        viewedRequests(requests, { isEveryTypeShown, isToolboxShown: false, status: 'all' }),
        filter,
        new Set(),
      ).map((request) => request.requestId);

    expect(ids('', false)).toEqual(['users', 'teams']);
    expect(ids(' LOGO ', true)).toEqual(['logo']);
  });

  it('hides what the Toolbox fetched through the page unless asked', () => {
    const map = sent('map', {
      request: {
        url: 'http://localhost:9090/app.js.map',
        urlFragment: '#toolbox-internal',
        method: 'GET',
        headers: {},
      },
    });
    const requests = withNetworkEvents(new Map(), [sent('users'), map]);
    const ids = (isToolboxShown: boolean) =>
      viewedRequests(requests, { isEveryTypeShown: false, isToolboxShown, status: 'all' }).map(
        (request) => request.requestId,
      );

    expect(ids(false)).toEqual(['users']);
    expect(ids(true)).toEqual(['users', 'map']);
  });
});

describe('status filters', () => {
  const answered = (requestId: string, status: number): NetworkEvent => ({
    method: 'Network.responseReceived',
    params: { requestId, type: 'Fetch', response: { status, statusText: '', headers: {}, mimeType: '' } },
  });
  const requests = withNetworkEvents(new Map(), [
    sent('ok'),
    answered('ok', 200),
    sent('missing'),
    answered('missing', 404),
    sent('broken'),
    answered('broken', 503),
    sent('offline'),
    { method: 'Network.loadingFailed', params: { requestId: 'offline', timestamp: 11, errorText: 'net::ERR' } },
  ]);
  const ids = (status: StatusFilter) =>
    viewedRequests(requests, { isEveryTypeShown: false, isToolboxShown: false, status }).map(
      (request) => request.requestId,
    );

  it('narrows to failures, 4xx or 5xx', () => {
    expect(ids('all')).toEqual(['ok', 'missing', 'broken', 'offline']);
    expect(ids('failed')).toEqual(['missing', 'broken', 'offline']);
    expect(ids('client')).toEqual(['missing']);
    expect(ids('server')).toEqual(['broken']);
  });

  it('keeps a request whose body holds the text though its URL does not', () => {
    const all = [...requests.values()];

    expect(textMatches(all, 'ok', new Set(['broken'])).map((request) => request.requestId)).toEqual(['ok', 'broken']);
  });
});

describe('requestName', () => {
  it('is the last path part with the query', () => {
    expect(requestName('http://localhost:9090/api/notifications/?unread=1')).toBe('notifications?unread=1');
    expect(requestName('http://localhost:9090/')).toBe('localhost:9090');
  });
});

describe('prettyBody', () => {
  it('indents JSON and leaves other text as it is', () => {
    expect(prettyBody('{"id":1}')).toEqual({ text: '{\n  "id": 1\n}', isJson: true });
    expect(prettyBody('<p>oi</p>')).toEqual({ text: '<p>oi</p>', isJson: false });
  });
});

describe('replayExpression', () => {
  it('calls fetch with the request and the new body', () => {
    const requests = withNetworkEvents(new Map(), [
      sent('sign-in', {
        request: {
          url: 'http://localhost:9090/api/sign-in',
          method: 'POST',
          headers: { ':path': '/api/sign-in', Authorization: 'Bearer x' },
          postData: '{"id":1}',
        },
      }),
    ]);
    const request = requests.get('sign-in');
    const calls: unknown[][] = [];
    const fetch = (...args: unknown[]) => {
      calls.push(args);
      return Promise.resolve();
    };

    if (request !== undefined) new Function('fetch', replayExpression(request, '{"id":2}'))(fetch);

    expect(calls).toEqual([
      [
        'http://localhost:9090/api/sign-in',
        { method: 'POST', headers: { Authorization: 'Bearer x' }, body: '{"id":2}', credentials: 'include' },
      ],
    ]);
  });
});
