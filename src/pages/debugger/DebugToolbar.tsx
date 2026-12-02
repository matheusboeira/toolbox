import { ArrowDownToLine, ArrowRight, ArrowUpFromLine, Pause, Play, Plug, RefreshCw, Unplug } from 'lucide-react';
import { BROWSERS, type Browser } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { DebuggerState } from './useDebugger.ts';

const STEP_BUTTONS = [
  { kind: 'resume', icon: Play, key: 'F5' },
  { kind: 'stepOver', icon: ArrowRight, key: 'F10' },
  { kind: 'stepInto', icon: ArrowDownToLine, key: 'F11' },
  { kind: 'stepOut', icon: ArrowUpFromLine, key: 'Shift+F11' },
] as const;

export type DebugToolbarProps = {
  browser: Browser;
  onBrowserChange: (browser: Browser) => void;
  debug: DebuggerState;
};

export function DebugToolbar({ browser, onBrowserChange, debug }: DebugToolbarProps) {
  const { t } = useTranslation();
  const isConnected = debug.status === 'connected';
  const isPaused = debug.frames !== undefined;

  function changeBrowser(value: string) {
    const picked = BROWSERS.find((option) => option === value);

    if (picked !== undefined) onBrowserChange(picked);
  }

  return (
    <section aria-label={t('debugger.toolbar')} className="flex flex-wrap items-center gap-2">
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
      {isConnected ? (
        <Button type="button" variant="outline" onClick={debug.disconnect}>
          <Unplug aria-hidden />
          {t('debugger.disconnect')}
        </Button>
      ) : (
        <Button type="button" disabled={debug.status === 'connecting'} onClick={() => debug.connect(browser)}>
          <Plug aria-hidden />
          {t(debug.status === 'connecting' ? 'debugger.connecting' : 'debugger.connect')}
        </Button>
      )}
      <Select value={debug.tabId ?? ''} onValueChange={debug.attach} disabled={!isConnected}>
        <SelectTrigger aria-label={t('debugger.tab')} className="w-72 max-lg:w-48">
          <SelectValue placeholder={t('debugger.pickTab')} />
        </SelectTrigger>
        <SelectContent position="popper" sideOffset={4}>
          {debug.tabs.map((tab) => (
            <SelectItem key={tab.targetId} value={tab.targetId} title={tab.url}>
              <span className="truncate">{tab.title || tab.url}</span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        disabled={!isConnected}
        aria-label={t('debugger.refreshTabs')}
        title={t('debugger.refreshTabs')}
        onClick={debug.refreshTabs}
      >
        <RefreshCw aria-hidden />
      </Button>
      <div className="ml-auto flex items-center gap-1">
        <Button
          type="button"
          variant="outline"
          size="icon"
          disabled={debug.tabId === undefined || isPaused}
          aria-label={t('debugger.steps.pause')}
          title={t('debugger.steps.pause')}
          onClick={debug.pause}
        >
          <Pause aria-hidden />
        </Button>
        {STEP_BUTTONS.map(({ kind, icon: Icon, key }) => (
          <Button
            key={kind}
            type="button"
            variant="outline"
            size="icon"
            disabled={!isPaused}
            aria-label={t(`debugger.steps.${kind}`)}
            title={`${t(`debugger.steps.${kind}`)} (${key})`}
            onClick={() => debug.step(kind)}
          >
            <Icon aria-hidden />
          </Button>
        ))}
      </div>
    </section>
  );
}
