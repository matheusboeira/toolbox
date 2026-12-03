import { ChevronDown, Copy, FlaskConical } from 'lucide-react';
import type { ReactNode } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button.tsx';
import { ButtonGroup } from '@/components/ui/button-group.tsx';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu.tsx';
import { t } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { COPY_FORMATS, type CopyFormat, copyText } from './copy-formats.ts';
import { hasReadableBody, type NetworkRequest } from './network-requests.ts';
import type { NetworkState } from './useNetwork.ts';

const MENU_GAP = 8;

type CopyChoice = CopyFormat | 'response';

export function copyToClipboard(text: string) {
  copyLoaded(Promise.resolve(text));
}

function copyLoaded(loading: Promise<string | undefined>) {
  loading
    .then((text) => {
      if (text === undefined) throw new Error(t('debugger.network.noBody'));
      return navigator.clipboard.writeText(text);
    })
    .then(() => toast.success(t('debugger.network.copied')))
    .catch((error: unknown) =>
      toast.error(t('debugger.network.copyFailed'), {
        description: error instanceof Error ? error.message : String(error),
      }),
    );
}

/**
 * The posted body and the response are asked of the browser at copy time, so a row copies without being opened.
 */
async function choiceText(network: NetworkState, request: NetworkRequest, choice: CopyChoice) {
  if (choice === 'response') return network.responseBody(request);

  return copyText(choice, request, await network.postData(request));
}

const canCopyResponse = (request: NetworkRequest): boolean =>
  request.finishedAt !== undefined && request.failure === undefined && hasReadableBody(request);

export type CopyMenuProps = { network: NetworkState; request: NetworkRequest };

/**
 * The button copies as cURL for bash; the menu holds the other formats, as the browser's own right-click "Copy" does.
 */
export function CopyMenu({ network, request }: CopyMenuProps) {
  const { t } = useTranslation();
  const copy = (choice: CopyChoice) => copyLoaded(choiceText(network, request, choice));

  return (
    <ButtonGroup>
      <Button type="button" variant="outline" size="xs" onClick={() => copy('curlBash')}>
        <Copy aria-hidden />
        {t('debugger.network.copyFormats.curlBash')}
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            type="button"
            variant="outline"
            size="icon-xs"
            aria-label={t('debugger.network.moreFormats')}
            title={t('debugger.network.moreFormats')}
          >
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" sideOffset={MENU_GAP} className="w-max">
          {COPY_FORMATS.map((format) => (
            <DropdownMenuItem key={format} onSelect={() => copy(format)}>
              {t(`debugger.network.copyFormats.${format}`)}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled={!canCopyResponse(request)} onSelect={() => copy('response')}>
            {t('debugger.network.copyResponse')}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </ButtonGroup>
  );
}

export type CopyContextMenuProps = CopyMenuProps & { onMock: () => void; children: ReactNode };

/**
 * The same choices as the detail's copy menu, on a right click over the row, under a way to mock the response.
 */
export function CopyContextMenu({ network, request, onMock, children }: CopyContextMenuProps) {
  const { t } = useTranslation();
  const copy = (choice: CopyChoice) => copyLoaded(choiceText(network, request, choice));

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent className="w-max">
        <ContextMenuItem onSelect={onMock}>
          <FlaskConical aria-hidden />
          {t('debugger.network.mock')}
        </ContextMenuItem>
        <ContextMenuSeparator />
        {COPY_FORMATS.map((format) => (
          <ContextMenuItem key={format} onSelect={() => copy(format)}>
            {t(`debugger.network.copyFormats.${format}`)}
          </ContextMenuItem>
        ))}
        <ContextMenuSeparator />
        <ContextMenuItem disabled={!canCopyResponse(request)} onSelect={() => copy('response')}>
          {t('debugger.network.copyResponse')}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
