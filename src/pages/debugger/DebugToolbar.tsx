import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { DebuggerShortcuts } from './DebuggerShortcuts.tsx';
import { PageEdits } from './PageEdits.tsx';
import { PanelToggles, type PanelTogglesProps } from './PanelToggles.tsx';
import { ProjectFolderMenu } from './ProjectFolderMenu.tsx';
import { RunControls } from './RunControls.tsx';
import { TargetMenu } from './TargetMenu.tsx';
import type { DebuggerState } from './useDebugger.ts';
import type { ProjectFolderState } from './useProjectFolder.ts';

export type DebugToolbarProps = {
  browser: Browser;
  onBrowserChange: (browser: Browser) => void;
  debug: DebuggerState;
  onRevealPaused: () => void;
  panels: PanelTogglesProps;
  projectFolder: ProjectFolderState;
  onShowEdited: () => void;
};

export function DebugToolbar({
  browser,
  onBrowserChange,
  debug,
  onRevealPaused,
  panels,
  projectFolder,
  onShowEdited,
}: DebugToolbarProps) {
  const { t } = useTranslation();

  return (
    <section aria-label={t('debugger.toolbar')} className="flex flex-wrap items-center gap-2">
      {debug.status === 'connected' ? (
        <>
          <TargetMenu browser={browser} debug={debug} />
          {debug.tabId !== undefined && (
            <>
              <ProjectFolderMenu projectFolder={projectFolder} />
              <PageEdits debug={debug} onShowEdited={onShowEdited} />
            </>
          )}
        </>
      ) : (
        <ConnectControls browser={browser} onBrowserChange={onBrowserChange} debug={debug} />
      )}
      <RunControls debug={debug} onRevealPaused={onRevealPaused} />
      <Separator orientation="vertical" className="mx-1 h-5 data-vertical:self-center" />
      <DebuggerShortcuts />
      {debug.status === 'connected' && <PanelToggles {...panels} />}
    </section>
  );
}

function ConnectControls({
  browser,
  onBrowserChange,
  debug,
}: Pick<DebugToolbarProps, 'browser' | 'onBrowserChange' | 'debug'>) {
  const { t } = useTranslation();

  function changeBrowser(value: string) {
    const picked = BROWSERS.find((option) => option === value);

    if (picked !== undefined) onBrowserChange(picked);
  }

  return (
    <>
      <ToggleGroup
        type="single"
        variant="outline"
        spacing={0}
        value={browser}
        onValueChange={changeBrowser}
        disabled={debug.status !== 'disconnected'}
        aria-label={t('debugger.browser')}
      >
        {BROWSERS.map((option) => (
          <ToggleGroupItem key={option} value={option} className="px-3 data-[state=on]:bg-selected">
            {t(`debugger.browsers.${option}`)}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <Button
        type="button"
        variant="outline"
        disabled={debug.status === 'connecting'}
        onClick={() => debug.connect(browser, 'dedicated')}
      >
        {t('debugger.profiles.dedicated.action')}
      </Button>
      {debug.status === 'connecting' && (
        <span className="text-muted-foreground text-sm">{t('debugger.connecting')}</span>
      )}
    </>
  );
}
