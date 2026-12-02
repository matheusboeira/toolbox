import { describe, expect, it } from 'vitest';
import { copyText } from './copy-formats.ts';
import { type NetworkEvent, withNetworkEvents } from './network-requests.ts';

const signIn: NetworkEvent = {
  method: 'Network.requestWillBeSent',
  params: {
    requestId: 'sign-in',
    loaderId: 'loader',
    timestamp: 1,
    type: 'Fetch',
    request: {
      url: 'http://localhost:9090/api/sign-in?next=%home',
      method: 'POST',
      headers: {
        ':authority': 'localhost:9090',
        'Content-Type': 'application/json',
        'Content-Length': '12',
        'User-Agent': 'Edge',
        Authorization: "Bearer D'Ana",
      },
    },
  },
};

const request = withNetworkEvents(new Map(), [signIn]).get('sign-in');
const body = '{"a":"x&y"}';

function copied(format: Parameters<typeof copyText>[0]): string {
  if (request === undefined) throw new Error('request not built');
  return copyText(format, request, body);
}

describe('copyText', () => {
  it('writes cURL for bash with single quotes', () => {
    expect(copied('curlBash')).toBe(
      [
        "curl 'http://localhost:9090/api/sign-in?next=%home'",
        '  -X POST',
        "  -H 'Content-Type: application/json'",
        "  -H 'User-Agent: Edge'",
        "  -H 'Authorization: Bearer D'\\''Ana'",
        `  --data-raw '{"a":"x&y"}'`,
      ].join(' \\\n'),
    );
  });

  it('writes cURL for cmd with every special character escaped', () => {
    const lines = copied('curlCmd').split(' ^\n');

    expect(lines[0]).toBe('curl ^"http://localhost:9090/api/sign-in?next=^%^home^"');
    expect(lines.at(-1)).toBe('  --data-raw ^"^{^\\^"a^\\^":^\\^"x^&y^\\^"^}^"');
  });

  it('writes PowerShell with Content-Type and User-Agent as parameters', () => {
    expect(copied('powerShell')).toBe(
      [
        "Invoke-WebRequest -UseBasicParsing -Uri 'http://localhost:9090/api/sign-in?next=%home'",
        '-Method POST',
        "-UserAgent 'Edge'",
        "-Headers @{\n  'Authorization' = 'Bearer D''Ana'\n}",
        "-ContentType 'application/json'",
        `-Body '{"a":"x&y"}'`,
      ].join(' `\n'),
    );
  });

  it('writes a fetch call that runs as it is', () => {
    const calls: unknown[][] = [];
    new Function('fetch', copied('fetch'))((...args: unknown[]) => calls.push(args));

    expect(calls[0]?.[1]).toMatchObject({ method: 'POST', body, credentials: 'include' });
  });
});
