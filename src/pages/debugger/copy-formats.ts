import type { NetworkRequest } from './network-requests.ts';

export const COPY_FORMATS = ['curlBash', 'curlCmd', 'powerShell', 'fetch', 'url'] as const;

/**
 * The browser and the connection write these themselves; copied, they would clash with what the tool sends.
 */
const SKIPPED_HEADERS = ['content-length', 'host', 'connection'];

const SHELL_LINE_END = ' \\\n';

const CMD_LINE_END = ' ^\n';

const POWERSHELL_LINE_END = ' `\n';

type Header = readonly [name: string, value: string];

function sentHeaders(request: NetworkRequest): Header[] {
  return Object.entries(request.requestHeaders).filter(
    ([name]) => !name.startsWith(':') && !SKIPPED_HEADERS.includes(name.toLowerCase()),
  );
}

const bashQuoted = (text: string): string => `'${text.replaceAll("'", "'\\''")}'`;

/**
 * cmd has no quoting that stops `&`, `|` or `%`: each special character gets its own `^`, inside `^"…^"` so curl still
 * sees one argument, and `%^` keeps `%name%` from expanding. The same escaping as the browser's own "Copy as cURL (cmd)".
 */
const cmdQuoted = (text: string): string =>
  `^"${text
    .replaceAll('\\', '\\\\')
    .replaceAll('"', '\\"')
    .replace(/[^\w\s\-:=+~'/.,?;()*`]/g, '^$&')
    .replace(/%(?=\w)/g, '%^')
    .replace(/\r?\n/g, '^\n\n')}^"`;

const powerShellQuoted = (text: string): string => `'${text.replaceAll("'", "''")}'`;

function curl(request: NetworkRequest, postData: string | undefined, quote: (text: string) => string, lineEnd: string) {
  const headers = sentHeaders(request).map(([name, value]) => `  -H ${quote(`${name}: ${value}`)}`);
  const body = postData === undefined ? [] : [`  --data-raw ${quote(postData)}`];

  return [`curl ${quote(request.url)}`, `  -X ${request.method}`, ...headers, ...body].join(lineEnd);
}

/**
 * Windows PowerShell 5.1 refuses Content-Type and User-Agent among `-Headers`: they have parameters of their own.
 */
function powerShell(request: NetworkRequest, postData: string | undefined): string {
  const headers = sentHeaders(request);
  const headerValue = (wanted: string) => headers.find(([name]) => name.toLowerCase() === wanted)?.[1];
  const others = headers.filter(([name]) => !['content-type', 'user-agent'].includes(name.toLowerCase()));
  const contentType = headerValue('content-type');
  const userAgent = headerValue('user-agent');
  const table = others.map(([name, value]) => `  ${powerShellQuoted(name)} = ${powerShellQuoted(value)}`);

  return [
    `Invoke-WebRequest -UseBasicParsing -Uri ${powerShellQuoted(request.url)}`,
    `-Method ${request.method}`,
    ...(userAgent === undefined ? [] : [`-UserAgent ${powerShellQuoted(userAgent)}`]),
    `-Headers @{\n${table.join('\n')}\n}`,
    ...(contentType === undefined ? [] : [`-ContentType ${powerShellQuoted(contentType)}`]),
    ...(postData === undefined ? [] : [`-Body ${powerShellQuoted(postData)}`]),
  ].join(POWERSHELL_LINE_END);
}

function fetchCall(request: NetworkRequest, postData: string | undefined): string {
  const init = {
    method: request.method,
    headers: Object.fromEntries(sentHeaders(request)),
    body: postData,
    credentials: 'include',
  };

  return `fetch(${JSON.stringify(request.url)}, ${JSON.stringify(init, null, 2)});`;
}

const COPIERS: Readonly<Record<CopyFormat, (request: NetworkRequest, postData: string | undefined) => string>> = {
  curlBash: (request, postData) => curl(request, postData, bashQuoted, SHELL_LINE_END),
  curlCmd: (request, postData) => curl(request, postData, cmdQuoted, CMD_LINE_END),
  powerShell,
  fetch: fetchCall,
  url: (request) => request.url,
};

export const copyText = (format: CopyFormat, request: NetworkRequest, postData: string | undefined): string =>
  COPIERS[format](request, postData);

export type CopyFormat = (typeof COPY_FORMATS)[number];
