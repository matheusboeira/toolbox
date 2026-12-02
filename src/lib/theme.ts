import { readStored, writeStored } from './browser-storage.ts';

export const THEMES = ['light', 'dark'] as const;

const DARK_QUERY = '(prefers-color-scheme: dark)';
const STORAGE_KEY = 'toolbox.theme';

const isTheme = (value: string | undefined): value is Theme => THEMES.some((theme) => theme === value);

export function savedTheme(): Theme | undefined {
  const saved = readStored(STORAGE_KEY);

  return isTheme(saved) ? saved : undefined;
}

export const systemTheme = (): Theme => (window.matchMedia(DARK_QUERY).matches ? 'dark' : 'light');

export const currentTheme = (): Theme => savedTheme() ?? systemTheme();

export function applyTheme(root: HTMLElement, theme: Theme): void {
  root.classList.toggle('dark', theme === 'dark');
}

export function pickTheme(root: HTMLElement, theme: Theme): void {
  writeStored(STORAGE_KEY, theme);
  applyTheme(root, theme);
}

export const shownTheme = (): Theme => (document.documentElement.classList.contains('dark') ? 'dark' : 'light');

export function subscribeToShownTheme(onChange: () => void): () => void {
  const observer = new MutationObserver(onChange);

  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });

  return () => observer.disconnect();
}

export function followTheme(root: HTMLElement): void {
  applyTheme(root, currentTheme());
  window.matchMedia(DARK_QUERY).addEventListener('change', () => applyTheme(root, currentTheme()));
}

export type Theme = (typeof THEMES)[number];
