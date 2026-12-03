import { createContext, use, useEffect } from 'react';

/**
 * Pages stay mounted once opened, so a hidden one keeps its connection and state. Its window shortcuts must check
 * `isActive`, or they would fire on the page in front.
 */
export type PageActivity = { isActive: boolean; onLiveChange: (isLive: boolean) => void };

export const PageActivityContext = createContext<PageActivity>({ isActive: true, onLiveChange: () => undefined });

export const useIsPageActive = (): boolean => use(PageActivityContext).isActive;

/**
 * Marks the page in the sidebar while it holds something running, such as a debugging session.
 */
export function useLiveIndicator(isLive: boolean) {
  const { onLiveChange } = use(PageActivityContext);

  useEffect(() => onLiveChange(isLive), [isLive, onLiveChange]);
}
