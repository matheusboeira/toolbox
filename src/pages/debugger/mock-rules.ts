import type { NetworkRequest } from './network-requests.ts';
import { exactUrlPattern } from './script-overrides.ts';
import type { FetchPattern } from './useFetchPatterns.ts';

export const MOCK_METHODS = ['ANY', 'GET', 'POST', 'PUT', 'PATCH', 'DELETE'] as const;

const MIN_STATUS = 100;

const MAX_STATUS = 599;

const HTTP_OK = 200;

const DEFAULT_CONTENT_TYPE = 'application/json';

/**
 * `urlPart` is any piece of the address: a rule answers every request whose URL contains it, on any site.
 */
export type MockRule = {
  id: string;
  isOn: boolean;
  method: MockMethod;
  urlPart: string;
  status: number;
  delayMilliseconds: number;
  headers: MockHeader[];
  body: string;
};

export type MockHeader = { name: string; value: string };

const isMockMethod = (value: unknown): value is MockMethod => MOCK_METHODS.some((method) => method === value);

const isMockHeader = (value: unknown): value is MockHeader =>
  typeof value === 'object' &&
  value !== null &&
  typeof (value as MockHeader).name === 'string' &&
  typeof (value as MockHeader).value === 'string';

export const isValidStatus = (status: number): boolean =>
  Number.isInteger(status) && status >= MIN_STATUS && status <= MAX_STATUS;

export function isMockRule(value: unknown): value is MockRule {
  if (typeof value !== 'object' || value === null) return false;
  const rule = value as MockRule;

  return (
    typeof rule.id === 'string' &&
    typeof rule.isOn === 'boolean' &&
    isMockMethod(rule.method) &&
    typeof rule.urlPart === 'string' &&
    isValidStatus(rule.status) &&
    Number.isFinite(rule.delayMilliseconds) &&
    Array.isArray(rule.headers) &&
    rule.headers.every(isMockHeader) &&
    typeof rule.body === 'string'
  );
}

export const doesRuleMatch = (rule: MockRule, method: string, url: string): boolean =>
  rule.urlPart !== '' && url.includes(rule.urlPart) && (rule.method === 'ANY' || rule.method === method);

/**
 * The first rule that is on and matches wins, so the order of the list decides between overlapping rules.
 */
export const ruleFor = (rules: readonly MockRule[], method: string, url: string): MockRule | undefined =>
  rules.find((rule) => rule.isOn && doesRuleMatch(rule, method, url));

/**
 * The browser pauses only these requests; the method is checked when one arrives.
 */
export function mockPatterns(rules: readonly MockRule[]): FetchPattern[] {
  const parts = new Set(rules.filter((rule) => rule.isOn && rule.urlPart !== '').map((rule) => rule.urlPart));

  return [...parts].map((part) => ({
    urlPattern: `*${exactUrlPattern(part)}*`,
    requestStage: 'Request',
  }));
}

/**
 * A cross-origin call reads a made-up response only if it allows the calling page, so the page's origin is
 * allowed unless the rule sets that header itself.
 */
export function responseHeadersOf(rule: MockRule, requestOrigin: string | undefined): MockHeader[] {
  const headers = rule.headers.filter((header) => header.name.trim() !== '');
  const has = (name: string) => headers.some((header) => header.name.toLowerCase() === name);

  if (requestOrigin === undefined || has('access-control-allow-origin')) return headers;
  return [
    ...headers,
    { name: 'Access-Control-Allow-Origin', value: requestOrigin },
    { name: 'Access-Control-Allow-Credentials', value: 'true' },
  ];
}

export const methodLabel = (rule: Pick<MockRule, 'method'>, anyLabel: string): string =>
  rule.method === 'ANY' ? anyLabel : rule.method;

export const newMockRule = (id: string): MockRule => ({
  id,
  isOn: true,
  method: 'ANY',
  urlPart: '',
  status: HTTP_OK,
  delayMilliseconds: 0,
  headers: [{ name: 'Content-Type', value: DEFAULT_CONTENT_TYPE }],
  body: '',
});

/**
 * The path alone, without the query, so the rule still matches when the query changes; ids in the path are left
 * for the user to cut.
 */
export function mockRuleFrom(id: string, request: NetworkRequest, body: string | undefined): MockRule {
  return {
    ...newMockRule(id),
    method: isMockMethod(request.method) ? request.method : 'ANY',
    urlPart: pathOf(request.url),
    status: request.status !== undefined && isValidStatus(request.status) ? request.status : HTTP_OK,
    headers: [
      { name: 'Content-Type', value: headerValue(request.responseHeaders, 'content-type') ?? DEFAULT_CONTENT_TYPE },
    ],
    body: body ?? '',
  };
}

/**
 * `name` in lower case; the browser keeps headers as the server wrote them.
 */
export const headerValue = (headers: Readonly<Record<string, string>>, name: string): string | undefined =>
  Object.entries(headers).find(([key]) => key.toLowerCase() === name)?.[1];

function pathOf(url: string): string {
  try {
    return new URL(url).pathname;
  } catch (error) {
    if (error instanceof TypeError) return url;
    throw error;
  }
}

/**
 * Where `part` sits in `url`, for marking it.
 */
export function partRanges(url: string, part: string): [number, number][] {
  const start = part === '' ? -1 : url.indexOf(part);

  return start < 0 ? [] : [[start, start + part.length]];
}

export type MockMethod = (typeof MOCK_METHODS)[number];
