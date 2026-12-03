import type { LucideIcon } from 'lucide-react';
import { createContext, use, useEffect } from 'react';

/**
 * An action the command palette offers; `hint` is its keyboard shortcut, if it has one.
 */
export type PageCommand = { id: string; label: string; icon?: LucideIcon; hint?: string; run: () => void };

/**
 * Pages stay mounted once opened, so a hidden one keeps its connection and state. Its window shortcuts must check
 * `isActive`, or they would fire on the page in front.
 */
export type PageActivity = {
  isActive: boolean;
  onLiveChange: (isLive: boolean) => void;
  onCommandsChange: (commands: readonly PageCommand[]) => void;
};

export const PageActivityContext = createContext<PageActivity>({
  isActive: true,
  onLiveChange: () => undefined,
  onCommandsChange: () => undefined,
});

export const useIsPageActive = (): boolean => use(PageActivityContext).isActive;

/**
 * Marks the page in the sidebar while it holds something running, such as a debugging session.
 */
export function useLiveIndicator(isLive: boolean) {
  const { onLiveChange } = use(PageActivityContext);

  useEffect(() => onLiveChange(isLive), [isLive, onLiveChange]);
}

/**
 * Hands the page's commands to the palette. They are read when it opens, so passing new ones costs no render.
 */
export function usePageCommands(commands: readonly PageCommand[]) {
  const { onCommandsChange } = use(PageActivityContext);

  useEffect(() => onCommandsChange(commands), [commands, onCommandsChange]);
}
