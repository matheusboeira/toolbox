import { Download, Ellipsis, Upload } from 'lucide-react';
import { toast } from 'sonner';
import { type FileKind, openText, saveTextAs } from '@/api/files.ts';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { exportedRules, importedRules } from './mock-rules.ts';
import type { MocksState } from './useMocks.ts';

const MENU_GAP = 8;

const RULES_FILE: FileKind = { name: 'JSON', extensions: ['json'] };

const DEFAULT_FILE_NAME = 'toolbox-simulacoes.json';

export function MockFileMenu({ mocks }: { mocks: MocksState }) {
  const { t, errorText } = useTranslation();
  const label = t('debugger.mocks.file.menu');

  function exportRules() {
    saveTextAs(DEFAULT_FILE_NAME, RULES_FILE, exportedRules(mocks.rules))
      .then((path) => path !== undefined && toast.success(t('debugger.mocks.file.exported'), { description: path }))
      .catch((error: unknown) => toast.error(t('debugger.mocks.file.exportFailed'), { description: errorText(error) }));
  }

  function importRules() {
    openText(RULES_FILE)
      .then((text) => {
        if (text === undefined) return;

        const rules = importedRules(text, () => crypto.randomUUID());
        mocks.add(rules);
        toast.success(t('debugger.mocks.file.imported', { count: rules.length }));
      })
      .catch((error: unknown) => toast.error(t('debugger.mocks.file.importFailed'), { description: errorText(error) }));
  }

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button type="button" variant="outline" size="icon-sm" aria-label={label} title={label} className="shrink-0">
          <Ellipsis aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={MENU_GAP} className="w-auto">
        <DropdownMenuItem disabled={mocks.rules.length === 0} onSelect={exportRules}>
          <Download aria-hidden />
          {t('debugger.mocks.file.export')}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={importRules}>
          <Upload aria-hidden />
          {t('debugger.mocks.file.import')}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
