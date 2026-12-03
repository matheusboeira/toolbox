export const SCRIPT_PARAMETERS = [
  'method',
  'url',
  'requestHeaders',
  'requestBody',
  'responseHeaders',
  'responseBody',
] as const;

type ScriptFunction = (...values: unknown[]) => Promise<unknown>;

const AsyncFunction = Object.getPrototypeOf(async () => undefined).constructor as new (
  ...parameterNamesThenBody: string[]
) => ScriptFunction;

/**
 * The user's own code, run in the app, never in the page. A body that is JSON arrives parsed.
 */
export async function runMockScript(script: string, input: ScriptInput): Promise<string> {
  const run = new AsyncFunction(...SCRIPT_PARAMETERS, script);
  const result = await run(...SCRIPT_PARAMETERS.map((name) => input[name]));

  if (typeof result === 'string') return result;
  if (result === undefined) return '';
  return JSON.stringify(result);
}

export function parsedBody(text: string | undefined): unknown {
  if (text === undefined || text === '') return undefined;

  try {
    return JSON.parse(text);
  } catch (error) {
    if (error instanceof SyntaxError) return text;
    throw error;
  }
}

/**
 * The 1-based line where the JSON breaks; an empty body is fine.
 */
export function jsonErrorLine(text: string): number | undefined {
  if (text.trim() === '') return undefined;

  try {
    JSON.parse(text);
    return undefined;
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error;
    const position = /position (\d+)/.exec(error.message)?.[1];
    const end = position === undefined ? text.length : Number(position);

    return text.slice(0, end).split('\n').length;
  }
}

export const scriptHeader = (): string => `async ({ ${SCRIPT_PARAMETERS.join(', ')} }) => {`;

export const headerRecord = (headers: readonly { name: string; value: string }[]): Record<string, string> =>
  Object.fromEntries(headers.map((header) => [header.name, header.value]));

export type ScriptInput = Record<(typeof SCRIPT_PARAMETERS)[number], unknown>;
