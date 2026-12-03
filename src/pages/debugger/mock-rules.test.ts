import { describe, expect, it } from 'vitest';
import {
  completeRule,
  exportedRules,
  importedRules,
  isMockRule,
  type MockRule,
  mockPatterns,
  mockRuleFrom,
  newMockRule,
  partRanges,
  responseHeadersOf,
  ruleFor,
  shadowingRule,
  withRuleMoved,
} from './mock-rules.ts';
import type { NetworkRequest } from './network-requests.ts';

const rule = (overrides: Partial<MockRule>): MockRule => ({ ...newMockRule('rule'), ...overrides });

const request = (overrides: Partial<NetworkRequest>): NetworkRequest => ({
  requestId: '1',
  method: 'GET',
  url: 'http://localhost:9090/api/workspaces/66f1/members?page=2',
  resourceType: 'Fetch',
  startedAt: 0,
  requestHeaders: {},
  postData: undefined,
  hasPostData: false,
  status: 200,
  statusText: 'OK',
  responseHeaders: { 'content-type': 'application/json; charset=utf-8' },
  mimeType: 'application/json',
  finishedAt: 1,
  encodedBytes: 10,
  failure: undefined,
  isFromToolbox: false,
  sentAt: undefined,
  ...overrides,
});

describe('shadowingRule', () => {
  const members = rule({ id: 'members', urlPart: '/members' });
  const page = rule({ id: 'page', method: 'GET', urlPart: '/members?page=2' });
  const post = rule({ id: 'post', method: 'POST', urlPart: '/members/new' });

  it('finds an earlier rule that is on and takes every call of this one', () => {
    expect(shadowingRule([members, page], page)?.id).toBe('members');
    expect(shadowingRule([page, members], page)).toBeUndefined();
    expect(shadowingRule([{ ...members, isOn: false }, page], page)).toBeUndefined();
  });

  it('lets a narrower method through', () => {
    const getMembers = { ...members, method: 'GET' as const };

    expect(shadowingRule([getMembers, post], post)).toBeUndefined();
    expect(shadowingRule([getMembers, page], page)?.id).toBe('members');
  });
});

describe('withRuleMoved', () => {
  const ids = (rules: readonly MockRule[]) => rules.map((kept) => kept.id);
  const rules = ['a', 'b', 'c'].map((id) => rule({ id }));

  it('moves a rule to the index given, clamped to the list', () => {
    expect(ids(withRuleMoved(rules, 'c', 0))).toEqual(['c', 'a', 'b']);
    expect(ids(withRuleMoved(rules, 'a', 2))).toEqual(['b', 'c', 'a']);
    expect(ids(withRuleMoved(rules, 'b', -1))).toEqual(['b', 'a', 'c']);
    expect(ids(withRuleMoved(rules, 'b', 9))).toEqual(['a', 'c', 'b']);
  });
});

describe('ruleFor', () => {
  const signIn = rule({ id: 'sign-in', method: 'POST', urlPart: 'auth/sign-in' });
  const anyMembers = rule({ id: 'members', urlPart: '/members' });

  it('matches a piece of the URL on any site, with the method asked for', () => {
    expect(ruleFor([signIn], 'POST', 'https://app.example.com/v2/auth/sign-in?remember=1')).toBe(signIn);
    expect(ruleFor([signIn], 'GET', 'http://localhost:9090/api/auth/sign-in')).toBeUndefined();
    expect(ruleFor([anyMembers], 'DELETE', 'http://localhost:9090/api/x/members')).toBe(anyMembers);
  });

  it('skips rules that are off or have no piece, and takes the first that matches', () => {
    const off = rule({ id: 'off', isOn: false, urlPart: '/members' });
    const empty = rule({ id: 'empty', urlPart: '' });

    expect(ruleFor([off, empty], 'GET', 'http://localhost/members')).toBeUndefined();
    expect(ruleFor([off, anyMembers, rule({ id: 'later', urlPart: 'members' })], 'GET', '/members')).toBe(anyMembers);
  });
});

describe('mockPatterns', () => {
  it('pauses each piece once at the request stage, escaping the browser wildcards', () => {
    const rules = [
      rule({ urlPart: '/members' }),
      rule({ urlPart: '/members', method: 'POST' }),
      rule({ urlPart: 'search?q=*' }),
      rule({ urlPart: 'off', isOn: false }),
      rule({ urlPart: '' }),
    ];

    expect(mockPatterns(rules)).toEqual([
      { urlPattern: '*/members*', requestStage: 'Request' },
      { urlPattern: '*search\\?q=\\**', requestStage: 'Request' },
    ]);
  });

  it('waits for the real response when a script calls the API', () => {
    const script = { bodyMode: 'javascript', urlPart: '/user' } as const;

    expect(mockPatterns([rule(script), rule({ ...script, isCallingApi: false })])).toEqual([
      { urlPattern: '*/user*', requestStage: 'Response' },
      { urlPattern: '*/user*', requestStage: 'Request' },
    ]);
  });
});

describe('responseHeadersOf', () => {
  it('lets a cross-origin page read the response unless the rule says otherwise', () => {
    const json = rule({
      headers: [
        { name: 'Content-Type', value: 'application/json' },
        { name: ' ', value: 'x' },
      ],
    });

    expect(responseHeadersOf(json, undefined)).toEqual([{ name: 'Content-Type', value: 'application/json' }]);
    expect(responseHeadersOf(json, 'http://localhost:9090')).toEqual([
      { name: 'Content-Type', value: 'application/json' },
      { name: 'Access-Control-Allow-Origin', value: 'http://localhost:9090' },
      { name: 'Access-Control-Allow-Credentials', value: 'true' },
    ]);

    const own = rule({ headers: [{ name: 'access-control-allow-origin', value: '*' }] });
    expect(responseHeadersOf(own, 'http://localhost:9090')).toEqual(own.headers);
  });

  it('keeps the real headers the rule does not replace, except those the new body changes', () => {
    const real = [
      { name: 'content-type', value: 'text/plain' },
      { name: 'Content-Length', value: '10' },
      { name: 'X-Trace', value: 'abc' },
    ];

    expect(responseHeadersOf(rule({}), undefined, real)).toEqual([
      { name: 'X-Trace', value: 'abc' },
      { name: 'Content-Type', value: 'application/json' },
    ]);
  });
});

describe('mockRuleFrom', () => {
  it('starts from the real call: its path, method, status, type and body', () => {
    expect(mockRuleFrom('new', request({ method: 'POST', status: 401 }), '{"error":1}')).toEqual({
      ...newMockRule('new'),
      method: 'POST',
      urlPart: '/api/workspaces/66f1/members',
      status: 401,
      headers: [{ name: 'Content-Type', value: 'application/json; charset=utf-8' }],
      body: '{"error":1}',
    });
  });

  it('falls back to any method, 200 and an empty body', () => {
    const made = mockRuleFrom('new', request({ method: 'OPTIONS', status: undefined }), undefined);

    expect([made.method, made.status, made.body]).toEqual(['ANY', 200, '']);
  });
});

describe('isMockRule', () => {
  it('keeps only well-formed stored rules', () => {
    expect(isMockRule(newMockRule('a'))).toBe(true);
    expect(isMockRule({ ...newMockRule('a'), status: 42 })).toBe(false);
    expect(isMockRule({ ...newMockRule('a'), method: 'TRACE' })).toBe(false);
    expect(isMockRule({ ...newMockRule('a'), headers: [{ name: 1 }] })).toBe(false);
    expect(isMockRule(null)).toBe(false);
    expect(isMockRule({ ...newMockRule('a'), bodyMode: 'xml' })).toBe(false);
  });

  it('completes a rule saved before scripts existed', () => {
    const { bodyMode, script, isCallingApi, ...old } = newMockRule('a');

    expect(isMockRule(old)).toBe(true);
    expect(completeRule(old)).toEqual({ ...old, bodyMode, script, isCallingApi });
  });
});

describe('partRanges', () => {
  it('marks where the piece sits in the URL', () => {
    expect(partRanges('http://x/api/auth/sign-in', 'auth/sign-in')).toEqual([[13, 25]]);
    expect(partRanges('http://x/api', 'nope')).toEqual([]);
    expect(partRanges('http://x/api', '')).toEqual([]);
  });
});

describe('exported rules', () => {
  it('come back with new ids, and leave out what is not a rule', () => {
    const kept = [rule({ id: 'a', urlPart: '/users' }), rule({ id: 'b', urlPart: '/teams', isOn: false })];
    let next = 0;
    const imported = importedRules(exportedRules(kept), () => `new-${++next}`);

    expect(imported).toEqual([
      { ...kept[0], id: 'new-1' },
      { ...kept[1], id: 'new-2' },
    ]);
    expect(importedRules(JSON.stringify([kept[0], { id: 'x' }]), () => 'y').map((found) => found.id)).toEqual(['y']);
    expect(importedRules('{"other": true}', () => 'z')).toEqual([]);
    expect(() => importedRules('not json', () => 'z')).toThrow();
  });
});
