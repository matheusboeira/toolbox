import { Plug } from 'lucide-react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select.tsx';
import { Separator } from '@/components/ui/separator.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { PanelToggles, type PanelTogglesProps } from './PanelToggles.tsx';
import { RunControls } from './RunControls.tsx';
import { TargetMenu } from './TargetMenu.tsx';
import type { DebuggerState } from './useDebugger.ts';

export type DebugToolbarProps = {
  browser: Browser;
  onBrowserChange: (browser: Browser) => void;
  debug: DebuggerState;
  onRevealPaused: () => void;
  panels: PanelTogglesProps;
};

export function DebugToolbar({ browser, onBrowserChange, debug, onRevealPaused, panels }: DebugToolbarProps) {
  const { t } = useTranslation();

  return (
    <section aria-label={t('debugger.toolbar')} className="flex flex-wrap items-center gap-2">
      {debug.status === 'connected' ? (
        <TargetMenu browser={browser} debug={debug} />
      ) : (
        <ConnectControls browser={browser} onBrowserChange={onBrowserChange} debug={debug} />
      )}
      <RunControls debug={debug} onRevealPaused={onRevealPaused} />
      {debug.status === 'connected' && (
        <>
          <Separator orientation="vertical" className="mx-1 h-5 self-center" />
          <PanelToggles {...panels} />
        </>
      )}
    </section>
  );
}

function ConnectControls({ browser, onBrowserChange, debug }: Omit<DebugToolbarProps, 'onRevealPaused' | 'panels'>) {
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
      <Button type="button" disabled={debug.status === 'connecting'} onClick={() => debug.connect(browser)}>
        <Plug aria-hidden />
        {t(debug.status === 'connecting' ? 'debugger.connecting' : 'debugger.connect')}
      </Button>
    </>
  );
}
