import { AppWindow, Plug } from 'lucide-react';
import type { Browser, Profile } from '@/api/debugger.ts';
import { Button } from '@/components/ui/button.tsx';
import { Card, CardContent } from '@/components/ui/card.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { DebuggerState } from './useDebugger.ts';

const CONNECT_ICONS = { dedicated: AppWindow, main: Plug } as const;

export type ConnectChoicesProps = { browser: Browser; debug: Pick<DebuggerState, 'status' | 'connect'> };

export function ConnectChoices({ browser, debug }: ConnectChoicesProps) {
  const { t } = useTranslation();

  return (
    <section aria-label={t('debugger.setup.title')} className="grid max-w-3xl gap-4 md:grid-cols-2">
      <ConnectChoice profile="dedicated" browser={browser} debug={debug} />
      <ConnectChoice profile="main" browser={browser} debug={debug} />
    </section>
  );
}

type ConnectChoiceProps = ConnectChoicesProps & { profile: Profile };

function ConnectChoice({ profile, browser, debug }: ConnectChoiceProps) {
  const { t } = useTranslation();
  const Icon = CONNECT_ICONS[profile];
  const browserName = t(`debugger.browsers.${browser}`);
  const description =
    profile === 'dedicated' ? t('debugger.setup.dedicated.description') : t(`debugger.setup.main.${browser}`);

  return (
    <Card>
      <CardContent className="flex h-full flex-col items-start gap-3">
        <Icon aria-hidden className="size-5 text-primary-ink" />
        <div className="flex flex-col gap-1">
          <h2 className="font-medium text-sm">{t(`debugger.setup.${profile}.title`, { browser: browserName })}</h2>
          <p className="text-muted-foreground text-sm">{description}</p>
        </div>
        <Button
          type="button"
          variant={profile === 'dedicated' ? 'default' : 'outline'}
          className="mt-auto"
          disabled={debug.status === 'connecting'}
          onClick={() => debug.connect(browser, profile)}
        >
          {t(`debugger.profiles.${profile}.action`)}
        </Button>
      </CardContent>
    </Card>
  );
}
