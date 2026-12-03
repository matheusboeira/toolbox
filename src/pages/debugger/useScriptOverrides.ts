import { useRef } from 'react';
import { base64Of, exactUrlPattern } from './script-overrides.ts';

type RequestPaused = { requestId: string; request: { url: string } };

/**
 * Browsers no longer swap a running script's code, so an edited script is served in place of the original on the
 * next load. The cache stays off meanwhile, or a cached copy would skip the interception.
 */
export function useScriptOverrides(call: (method: string, params?: object) => Promise<unknown>) {
  const overrides = useRef(new Map<string, string>());

  async function sync() {
    const urls = [...overrides.current.keys()];

    await call('Network.setCacheDisabled', { cacheDisabled: urls.length > 0 });
    if (urls.length === 0) {
      await call('Fetch.disable');
      return;
    }
    await call('Fetch.enable', {
      patterns: urls.map((url) => ({ urlPattern: exactUrlPattern(url), requestStage: 'Request' })),
    });
  }

  async function serve({ requestId, request }: RequestPaused) {
    const text = overrides.current.get(request.url);

    if (text === undefined) {
      await call('Fetch.continueRequest', { requestId });
      return;
    }
    await call('Fetch.fulfillRequest', {
      requestId,
      responseCode: 200,
      responseHeaders: [{ name: 'Content-Type', value: 'text/javascript; charset=utf-8' }],
      body: base64Of(text),
    });
  }

  return {
    has: (scriptUrl: string) => overrides.current.has(scriptUrl),
    set: (scriptUrl: string, text: string) => {
      overrides.current.set(scriptUrl, text);
      return sync();
    },
    remove: (scriptUrls: readonly string[]) => {
      for (const url of scriptUrls) overrides.current.delete(url);
      return sync();
    },
    serve,
    clear: () => {
      overrides.current = new Map();
    },
  };
}
