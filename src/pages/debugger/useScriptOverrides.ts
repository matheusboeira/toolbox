import { useEffect, useRef } from 'react';
import { base64Of, exactUrlPattern, textOfBase64 } from './script-overrides.ts';

/**
 * `original` is the file as the server sent it when the edit was made; only that file takes `served` in its place.
 */
export type Override = { original: string; served: string };

type RequestPaused = { requestId: string; request: { url: string }; responseStatusCode?: number };

const HTTP_OK = 200;

/**
 * Browsers no longer swap a running script's code, so an edited script is served in place of the original on the
 * next load, checked against the server's response first: a file that changed since keeps its own code, and
 * `onStale` hears of it. The cache stays off meanwhile, or a cached copy would skip the interception.
 */
export function useScriptOverrides(
  call: (method: string, params?: object) => Promise<unknown>,
  onStale: (url: string) => void,
) {
  const overrides = useRef(new Map<string, Override>());
  const onStaleRef = useRef(onStale);

  useEffect(() => {
    onStaleRef.current = onStale;
  });

  async function sync() {
    const urls = [...overrides.current.keys()];

    await call('Network.setCacheDisabled', { cacheDisabled: urls.length > 0 });
    if (urls.length === 0) {
      await call('Fetch.disable');
      return;
    }
    await call('Fetch.enable', {
      patterns: urls.map((url) => ({ urlPattern: exactUrlPattern(url), requestStage: 'Response' })),
    });
  }

  async function responseText(requestId: string): Promise<string> {
    const { body, base64Encoded } = (await call('Fetch.getResponseBody', { requestId })) as {
      body: string;
      base64Encoded: boolean;
    };

    return base64Encoded ? textOfBase64(body) : body;
  }

  async function serve({ requestId, request, responseStatusCode }: RequestPaused) {
    const override = overrides.current.get(request.url);
    const isServed = override !== undefined && responseStatusCode === HTTP_OK;
    const isCurrent = isServed && (await responseText(requestId)) === override.original;

    if (!isCurrent || override === undefined) {
      await call('Fetch.continueRequest', { requestId });
      if (isServed) onStaleRef.current(request.url);
      return;
    }
    await call('Fetch.fulfillRequest', {
      requestId,
      responseCode: HTTP_OK,
      responseHeaders: [{ name: 'Content-Type', value: 'text/javascript; charset=utf-8' }],
      body: base64Of(override.served),
    });
  }

  return {
    has: (url: string) => overrides.current.has(url),
    set: (url: string, override: Override) => {
      overrides.current.set(url, override);
      return sync();
    },
    remove: (urls: readonly string[]) => {
      for (const url of urls) overrides.current.delete(url);
      return sync();
    },
    serve,
    clear: () => {
      overrides.current = new Map();
    },
  };
}
