import { describe, expect, it } from 'vitest';
import { harOf } from './har.ts';
import type { NetworkRequest } from './network-requests.ts';

const request: NetworkRequest = {
  requestId: 'sign-in',
  method: 'POST',
  url: 'http://localhost:9090/api/sign-in?next=%2Fhome',
  resourceType: 'Fetch',
  startedAt: 100,
  requestHeaders: { 'Content-Type': 'application/json' },
  postData: '{"email":"a@b.c"}',
  hasPostData: true,
  status: 200,
  statusText: 'OK',
  responseHeaders: { 'content-type': 'application/json' },
  mimeType: 'application/json',
  finishedAt: 100.25,
  encodedBytes: 640,
  failure: undefined,
  isFromToolbox: false,
  sentAt: 1_764_000_000,
};

describe('harOf', () => {
  it('writes each request with its headers, query, posted body and the response body kept', () => {
    const [entry] = harOf([request], new Map([['sign-in', '{"ok":true}']]), '0.1.0').log.entries;

    expect(entry).toMatchObject({
      startedDateTime: '2025-11-24T16:00:00.000Z',
      time: 250,
      request: {
        method: 'POST',
        queryString: [{ name: 'next', value: '/home' }],
        headers: [{ name: 'Content-Type', value: 'application/json' }],
        postData: { mimeType: 'application/json', text: '{"email":"a@b.c"}' },
      },
      response: { status: 200, content: { mimeType: 'application/json', text: '{"ok":true}' }, bodySize: 640 },
    });
  });

  it('leaves out the bodies it does not have', () => {
    const [entry] = harOf([{ ...request, postData: undefined }], new Map(), '0.1.0').log.entries;

    expect(entry?.request).not.toHaveProperty('postData');
    expect(entry?.response.content).toEqual({ size: -1, mimeType: 'application/json' });
  });
});
