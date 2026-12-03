import { FolderCode, FolderOpen, FolderX } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { folderName } from './project-folder.ts';
import type { ProjectFolderState } from './useProjectFolder.ts';

const MENU_GAP = 8;

/**
 * The folder belongs to the page's origin, like the stored edits, so it sits with them in the toolbar.
 */
export function ProjectFolderMenu({ projectFolder }: { projectFolder: ProjectFolderState }) {
  const { t } = useTranslation();
  const { project, choose, forget } = projectFolder;

  if (project === undefined) {
    return (
      <Button type="button" variant="outline" title={t('debugger.project.pickTitle')} onClick={choose}>
        <FolderCode aria-hidden />
        {t('debugger.project.label')}
      </Button>
    );
  }

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button type="button" variant="outline" title={project.folder} className="max-w-48">
          <FolderCode aria-hidden />
          <span className="truncate">{folderName(project.folder)}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" sideOffset={MENU_GAP} className="w-auto min-w-48 max-w-96">
        <DropdownMenuLabel className="truncate font-normal text-muted-foreground" title={project.folder}>
          {project.folder}
        </DropdownMenuLabel>
        <DropdownMenuItem onSelect={choose}>
          <FolderOpen aria-hidden />
          {t('debugger.project.changeAction')}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={forget}>
          <FolderX aria-hidden />
          {t('debugger.project.forget')}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
