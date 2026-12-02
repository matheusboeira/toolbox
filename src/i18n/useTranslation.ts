import { errorText, t } from './translate.ts';

/**
 * shortcut: one language, so nothing to subscribe to; once a second locale exists, read the picked one from a
 * provider here and every component already calling this re-renders in it.
 */
export function useTranslation() {
  return { t, errorText };
}
