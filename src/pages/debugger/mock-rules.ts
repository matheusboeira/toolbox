import { parsedBody, type ScriptInput } from './mock-script.ts';
import type { NetworkRequest } from './network-requests.ts';
import { exactUrlPattern } from './script-overrides.ts';
import type { FetchPattern } from './useFetchPatterns.ts';

export const MOCK_METHODS = ['ANY', 'GET', 'POST', 'PUT', 'PATCH', 'DELETE'] as const;

export const BODY_MODES = ['json', 'javascript'] as const;

export const SCRIPT_TEMPLATE = '  return {\n    ...responseBody,\n  };';

const MIN_STATUS = 100;

const MAX_STATUS = 599;

const HTTP_OK = 200;

const DEFAULT_CONTENT_TYPE = 'application/json';

/**
 * The headers the browser computes again for the body it is handed.
 */
const RECOMPUTED_HEADERS = ['content-length', 'content-encoding'];

/**
 * `urlPart` is any piece of the address: a rule answers every request whose URL contains it, on any site. `body` and
 * `script` are both kept, so switching `bodyMode` loses neither; `isCallingApi` applies to the script alone.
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
  bodyMode: BodyMode;
  script: string;
  isCallingApi: boolean;
};

/**
 * Rules saved before the script existed lack its fields.
 */
type StoredMockRule = Omit<MockRule, ScriptField> & Partial<Pick<MockRule, ScriptField>>;

export type MockHeader = { name: string; value: string };

const isMockMethod = (value: unknown): value is MockMethod => MOCK_METHODS.some((method) => method === value);

const isBodyMode = (value: unknown): value is BodyMode => BODY_MODES.some((mode) => mode === value);

const isMockHeader = (value: unknown): value is MockHeader =>
  typeof value === 'object' &&
  value !== null &&
  typeof (value as MockHeader).name === 'string' &&
  typeof (value as MockHeader).value === 'string';

export const isValidStatus = (status: number): boolean =>
  Number.isInteger(status) && status >= MIN_STATUS && status <= MAX_STATUS;

export function isMockRule(value: unknown): value is StoredMockRule {
  if (typeof value !== 'object' || value === null) return false;
  const rule = value as StoredMockRule;

  return (
    typeof rule.id === 'string' &&
    typeof rule.isOn === 'boolean' &&
    isMockMethod(rule.method) &&
    typeof rule.urlPart === 'string' &&
    isValidStatus(rule.status) &&
    Number.isFinite(rule.delayMilliseconds) &&
    Array.isArray(rule.headers) &&
    rule.headers.every(isMockHeader) &&
    typeof rule.body === 'string' &&
    (rule.bodyMode === undefined || isBodyMode(rule.bodyMode)) &&
    (rule.script === undefined || typeof rule.script === 'string') &&
    (rule.isCallingApi === undefined || typeof rule.isCallingApi === 'boolean')
  );
}

export const completeRule = (rule: StoredMockRule): MockRule => ({
  ...rule,
  bodyMode: rule.bodyMode ?? 'json',
  script: rule.script ?? SCRIPT_TEMPLATE,
  isCallingApi: rule.isCallingApi ?? true,
});

const EXPORT_VERSION = 1;

export const exportedRules = (rules: readonly MockRule[]): string =>
  JSON.stringify({ toolboxMocks: EXPORT_VERSION, rules }, null, 2);

/**
 * The rules of an exported file, or a bare list of them, each with a new id so they never replace the ones kept.
 * Entries that are not rules are left out; text that is not JSON throws.
 */
export function importedRules(text: string, newId: () => string): MockRule[] {
  const parsed: unknown = JSON.parse(text);
  const list: unknown = Array.isArray(parsed) ? parsed : Reflect.get(Object(parsed), 'rules');

  return Array.isArray(list) ? list.filter(isMockRule).map((rule) => completeRule({ ...rule, id: newId() })) : [];
}

/**
 * The input a script gets, from a request the page made, to try it without waiting for the next call.
 */
export const scriptInputOf = (request: NetworkRequest, responseBody: string | undefined): ScriptInput => ({
  method: request.method,
  url: request.url,
  requestHeaders: request.requestHeaders,
  requestBody: parsedBody(request.postData),
  responseHeaders: request.responseHeaders,
  responseBody: parsedBody(responseBody),
});

/**
 * Such a rule lets the request reach the server and answers once the real response is back.
 */
export const isResponseRule = (rule: MockRule): boolean => rule.bodyMode === 'javascript' && rule.isCallingApi;

export const doesRuleMatch = (rule: MockRule, method: string, url: string): boolean =>
  rule.urlPart !== '' && url.includes(rule.urlPart) && (rule.method === 'ANY' || rule.method === method);

/**
 * The first rule that is on and matches wins, so the order of the list decides between overlapping rules.
 */
export const ruleFor = (rules: readonly MockRule[], method: string, url: string): MockRule | undefined =>
  rules.find((rule) => rule.isOn && doesRuleMatch(rule, method, url));

/**
 * An earlier rule that is on answers every call this one would, so this one never answers.
 */
export function shadowingRule(rules: readonly MockRule[], rule: MockRule): MockRule | undefined {
  const earlier = rules.slice(
    0,
    Math.max(
      rules.findIndex((kept) => kept.id === rule.id),
      0,
    ),
  );

  return earlier.find(
    (candidate) =>
      candidate.isOn &&
      candidate.urlPart !== '' &&
      rule.urlPart.includes(candidate.urlPart) &&
      (candidate.method === 'ANY' || candidate.method === rule.method),
  );
}

export function withRuleMoved(rules: readonly MockRule[], id: string, targetIndex: number): MockRule[] {
  const moved = rules.find((rule) => rule.id === id);
  if (moved === undefined) return [...rules];

  const kept = rules.filter((rule) => rule.id !== id);
  return kept.toSpliced(Math.min(Math.max(targetIndex, 0), kept.length), 0, moved);
}

/**
 * The browser pauses only these requests; the method is checked when one arrives.
 */
export function mockPatterns(rules: readonly MockRule[]): FetchPattern[] {
  const patterns = rules
    .filter((rule) => rule.isOn && rule.urlPart !== '')
    .map(
      (rule): FetchPattern => ({
        urlPattern: `*${exactUrlPattern(rule.urlPart)}*`,
        requestStage: isResponseRule(rule) ? 'Response' : 'Request',
      }),
    );

  return [...new Map(patterns.map((pattern) => [`${pattern.requestStage} ${pattern.urlPattern}`, pattern])).values()];
}

/**
 * A cross-origin call reads a made-up response only if it allows the calling page, so the page's origin is
 * allowed unless the rule sets that header itself. The rule's headers replace the real ones of the same name.
 */
export function responseHeadersOf(
  rule: MockRule,
  requestOrigin: string | undefined,
  realHeaders: readonly MockHeader[] = [],
): MockHeader[] {
  const own = rule.headers.filter((header) => header.name.trim() !== '');
  const isOwn = (name: string) => own.some((header) => header.name.toLowerCase() === name.toLowerCase());
  const kept = realHeaders.filter(
    (header) => !isOwn(header.name) && !RECOMPUTED_HEADERS.includes(header.name.toLowerCase()),
  );
  const headers = [...kept, ...own];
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
  bodyMode: 'json',
  script: SCRIPT_TEMPLATE,
  isCallingApi: true,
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

export type BodyMode = (typeof BODY_MODES)[number];

type ScriptField = 'bodyMode' | 'script' | 'isCallingApi';
