import { toast } from 'sonner';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { definitionOf, type Word } from './definitions.ts';
import {
  close,
  follow,
  goBack,
  goForward,
  isOpenFiles,
  NO_OPEN_FILES,
  type OpenFiles,
  type Place,
  pin,
  visit,
  visitDefinition,
  visitPinned,
} from './open-files.ts';
import type { Source } from './scripts.ts';

export function useOpenFiles(sources: ReadonlyMap<string, Source>) {
  const { t } = useTranslation();
  const [files, setFiles] = useStoredValue<OpenFiles>('toolbox.debugger.openFiles', NO_OPEN_FILES, isOpenFiles);

  function goToDefinition(url: string, line: number, word: Word) {
    const definition = definitionOf(sources, url, line, word);

    if (definition === undefined) {
      toast.info(t('debugger.definition.notFound', { name: word.name }));
      return;
    }
    setFiles((current) => visitDefinition(current, { url, line }, definition));
  }

  return {
    ...files,
    visit: (place: Place) => setFiles((current) => visit(current, place)),
    visitPinned: (place: Place) => setFiles((current) => visitPinned(current, place)),
    follow: (place: Place) => setFiles((current) => follow(current, place)),
    pin: (url: string) => setFiles((current) => pin(current, url)),
    close: (url: string) => setFiles((current) => close(current, url)),
    goBack: () => setFiles(goBack),
    goForward: () => setFiles(goForward),
    goToDefinition,
  };
}

export type OpenFilesState = ReturnType<typeof useOpenFiles>;
