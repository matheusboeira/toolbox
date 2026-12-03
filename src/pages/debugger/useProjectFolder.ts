import { open } from '@tauri-apps/plugin-dialog';
import { toast } from 'sonner';
import { useStoredList } from '@/components/useStoredList.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { isProjectFolder, type ProjectFolder } from './project-folder.ts';

/**
 * Picking a folder through the lock means the user wants to save, so it starts editable.
 */
export function useProjectFolder(origin: string | undefined) {
  const { t, errorText } = useTranslation();
  const { list, update } = useStoredList('toolbox.debugger.projectFolders', isProjectFolder);
  const project = list.find((known) => known.origin === origin);

  function store(next: ProjectFolder) {
    update((current) => [...current.filter((known) => known.origin !== next.origin), next]);
  }

  function choose() {
    if (origin === undefined) return;

    open({ directory: true, multiple: false, title: t('debugger.project.pick') })
      .then((folder) => {
        if (folder !== null) store({ origin, folder, isEditable: project?.isEditable ?? true });
      })
      .catch((error: unknown) => toast.error(t('debugger.project.pickFailed'), { description: errorText(error) }));
  }

  function toggleEditable() {
    if (project === undefined) return choose();

    store({ ...project, isEditable: !project.isEditable });
  }

  function forget() {
    update((current) => current.filter((known) => known.origin !== origin));
  }

  return { project, choose, toggleEditable, forget };
}

export type ProjectFolderState = ReturnType<typeof useProjectFolder>;
