import { useEffect, useEffectEvent, useState } from 'react';
import { listPorts, type PortsSnapshot } from '@/api/ports.ts';

const REFRESH_MILLISECONDS = 3000;

/**
 * The ports and their processes, read again every few seconds while the page is in front.
 */
export function usePorts(isActive: boolean) {
  const [snapshot, setSnapshot] = useState<PortsSnapshot>();
  const [error, setError] = useState<unknown>();

  const refresh = useEffectEvent(() => {
    listPorts()
      .then((next) => {
        setSnapshot(next);
        setError(undefined);
      })
      .catch(setError);
  });

  useEffect(() => {
    if (!isActive) return;

    refresh();
    const timer = window.setInterval(refresh, REFRESH_MILLISECONDS);

    return () => window.clearInterval(timer);
  }, [isActive]);

  return { snapshot, error, refresh: () => refresh() };
}
