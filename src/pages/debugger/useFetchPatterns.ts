import { useRef } from 'react';
import { textOfBase64 } from './script-overrides.ts';

export type FetchPattern = { urlPattern: string; requestStage: 'Request' | 'Response' };

/**
 * A request paused before it was sent carries no response yet.
 */
export type FetchPaused = {
  requestId: string;
  networkId?: string;
  request: { url: string; method: string; headers: Record<string, string>; postData?: string };
  responseStatusCode?: number;
  responseHeaders?: { name: string; value: string }[];
  responseErrorReason?: string;
};

export const isPausedBeforeSending = (paused: FetchPaused): boolean =>
  paused.responseStatusCode === undefined && paused.responseErrorReason === undefined;

type Call = (method: string, params?: object) => Promise<unknown>;

export async function responseTextOf(call: Call, requestId: string): Promise<string> {
  const { body, base64Encoded } = (await call('Fetch.getResponseBody', { requestId })) as {
    body: string;
    base64Encoded: boolean;
  };

  return base64Encoded ? textOfBase64(body) : body;
}

/**
 * Each `Fetch.enable` replaces the patterns before it, so the edited scripts and the mock rules are sent together.
 * The cache stays off while anything is intercepted, or a cached copy would skip the interception.
 */
export function useFetchPatterns(call: Call) {
  const owned = useRef(new Map<FetchOwner, readonly FetchPattern[]>());

  async function set(owner: FetchOwner, patterns: readonly FetchPattern[]) {
    owned.current.set(owner, patterns);
    const all = [...owned.current.values()].flat();

    await call('Network.setCacheDisabled', { cacheDisabled: all.length > 0 });
    if (all.length === 0) await call('Fetch.disable');
    else await call('Fetch.enable', { patterns: all });
  }

  return {
    set,
    clear: () => {
      owned.current = new Map();
    },
  };
}

type FetchOwner = 'scriptOverrides' | 'mocks';

export type SetFetchPatterns = ReturnType<typeof useFetchPatterns>['set'];
