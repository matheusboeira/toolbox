import { useEffect, useRef, useState } from 'react';
import { hasReadableBody, isPending, type NetworkRequest } from './network-requests.ts';
import type { NetworkState } from './useNetwork.ts';

/**
 * Bodies are asked of the browser all at once, so a pass asks for at most this many.
 */
const MAX_BODIES_PER_PASS = 100;

/**
 * The ids of the requests whose response or posted body holds the text. Bodies are asked of the browser once and
 * kept; one it no longer has counts as empty.
 */
export function useBodySearch(network: NetworkState, requests: readonly NetworkRequest[], text: string) {
  const [bodies, setBodies] = useState<ReadonlyMap<string, string>>(new Map());
  const asked = useRef(new Set<string>());
  const needle = text.trim().toLowerCase();
  const missing =
    needle === ''
      ? []
      : requests.filter((request) => hasReadableBody(request) && !isPending(request) && !bodies.has(request.requestId));

  useEffect(() => {
    const asking = missing.filter((request) => !asked.current.has(request.requestId)).slice(0, MAX_BODIES_PER_PASS);
    if (asking.length === 0) return;

    for (const request of asking) asked.current.add(request.requestId);
    Promise.all(
      asking.map((request) =>
        network
          .responseBody(request)
          .catch(() => undefined)
          .then((body) => [request.requestId, body ?? ''] as const),
      ),
    )
      .then((found) => setBodies((current) => new Map([...current, ...found])))
      .catch(() => undefined);
  }, [missing, network]);

  const matches = requests.filter(
    (request) =>
      needle !== '' &&
      ((bodies.get(request.requestId) ?? '').toLowerCase().includes(needle) ||
        (request.postData ?? '').toLowerCase().includes(needle)),
  );

  return { matches: new Set(matches.map((request) => request.requestId)), bodies };
}
