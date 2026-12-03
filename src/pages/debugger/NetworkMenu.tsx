import { cn } from 'cn';
import { Download, Ellipsis, Gauge } from 'lucide-react';
import { Button } from '@/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { NETWORK_SPEEDS } from './network-requests.ts';
import type { NetworkState } from './useNetwork.ts';

const MENU_GAP = 8;

export type NetworkMenuProps = { network: NetworkState; canExport: boolean; onExport: () => void };

/**
 * While the network is slowed, the button says so: a slowed page is easy to forget about.
 */
export function NetworkMenu({ network, canExport, onExport }: NetworkMenuProps) {
  const { t } = useTranslation();
  const isSlowed = network.speed !== 'full';
  const label = t('debugger.network.menu');

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-label={label}
          title={label}
          className={cn('shrink-0', isSlowed && 'bg-primary/10 text-primary-ink hover:bg-primary/20')}
        >
          {isSlowed ? <Gauge aria-hidden /> : <Ellipsis aria-hidden />}
          {isSlowed && t(`debugger.network.speeds.${network.speed}`)}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={MENU_GAP} className="w-auto min-w-44">
        <DropdownMenuItem disabled={!canExport} onSelect={onExport}>
          <Download aria-hidden />
          {t('debugger.network.exportHar')}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuLabel>{t('debugger.network.speed')}</DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={network.speed}
          onValueChange={(value) => {
            const speed = NETWORK_SPEEDS.find((known) => known === value);
            if (speed !== undefined) network.changeSpeed(speed);
          }}
        >
          {NETWORK_SPEEDS.map((speed) => (
            <DropdownMenuRadioItem key={speed} value={speed}>
              {t(`debugger.network.speeds.${speed}`)}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
