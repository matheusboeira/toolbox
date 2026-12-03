import { AppWindow, Plug } from 'lucide-react';
import { BROWSERS, type Browser, type Profile } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PageEdits } from './PageEdits.tsx';
import { PanelToggles, type PanelTogglesProps } from './PanelToggles.tsx';
import { ProjectFolderMenu } from './ProjectFolderMenu.tsx';
import { RunControls } from './RunControls.tsx';
import { ShortcutsHelp } from './ShortcutsHelp.tsx';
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
};

export function DebugToolbar({
  browser,
  onBrowserChange,
  debug,
  onRevealPaused,
  panels,
  projectFolder,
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
              <PageEdits debug={debug} />
            </>
          )}
        </>
      ) : (
        <ConnectControls browser={browser} onBrowserChange={onBrowserChange} debug={debug} />
      )}
      <RunControls debug={debug} onRevealPaused={onRevealPaused} />
      {debug.status === 'connected' && (
        <>
          <Separator orientation="vertical" className="mx-1 h-5 data-vertical:self-center" />
          <PanelToggles {...panels} />
        </>
      )}
      <div className="ml-auto">
        <ShortcutsHelp />
      </div>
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
      <Select value={browser} onValueChange={changeBrowser} disabled={debug.status !== 'disconnected'}>
        <SelectTrigger aria-label={t('debugger.browser')} className="w-32">
          <SelectValue />
        </SelectTrigger>
        <SelectContent position="popper" sideOffset={4}>
          {BROWSERS.map((option) => (
            <SelectItem key={option} value={option}>
              {t(`debugger.browsers.${option}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <ConnectButton profile="dedicated" browser={browser} debug={debug} />
      <ConnectButton profile="main" browser={browser} debug={debug} />
      {debug.status === 'connecting' && (
        <span className="text-muted-foreground text-sm">{t('debugger.connecting')}</span>
      )}
    </>
  );
}

const CONNECT_ICONS = { dedicated: AppWindow, main: Plug } as const;

const TOOLTIP_GAP = 8;

type ConnectButtonProps = { profile: Profile; browser: Browser; debug: DebuggerState };

function ConnectButton({ profile, browser, debug }: ConnectButtonProps) {
  const { t } = useTranslation();
  const Icon = CONNECT_ICONS[profile];
  const browserName = t(`debugger.browsers.${browser}`);

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          variant={profile === 'dedicated' ? 'default' : 'outline'}
          disabled={debug.status === 'connecting'}
          onClick={() => debug.connect(browser, profile)}
        >
          <Icon aria-hidden />
          {t(`debugger.profiles.${profile}.action`)}
        </Button>
      </TooltipTrigger>
      <TooltipContent side="bottom" sideOffset={TOOLTIP_GAP} className="max-w-80 text-left">
        {t(`debugger.profiles.${profile}.tip`, { browser: browserName })}
      </TooltipContent>
    </Tooltip>
  );
}
