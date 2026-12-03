import { cn } from 'cn';
import { useEffect, useId, useRef, useState } from 'react';
import { VList, type VListHandle } from 'virtua';
import { Button } from '@/components/ui/button.tsx';
import { ButtonGroup } from '@/components/ui/button-group.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import { Input } from '@/components/ui/input.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes } from '@/lib/format.ts';
import { CopyContextMenu } from './CopyMenu.tsx';
import { type Neighbors, NetworkDetail } from './NetworkDetail.tsx';
import {
  durationMilliseconds,
  isFailed,
  type NetworkRequest,
  requestName,
  requestPath,
  shownRequests,
} from './network-requests.ts';
import type { NetworkState } from './useNetwork.ts';

const END_SLACK_PIXELS = 24;

export type NetworkPanelProps = { network: NetworkState; isPaused: boolean };

export function NetworkPanel({ network, isPaused }: NetworkPanelProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const [isEveryTypeShown, setIsEveryTypeShown] = useState(false);
  const [openId, setOpenId] = useState<string>();
  const keepId = useId();
  const opened = openId === undefined ? undefined : network.requests.get(openId);
  const shown = shownRequests(network.requests, filter, isEveryTypeShown);

  if (opened !== undefined) {
    return (
      <NetworkDetail
        key={opened.requestId}
        request={opened}
        network={network}
        isPaused={isPaused}
        neighbors={neighborsOf(shown, opened.requestId)}
        onOpen={setOpenId}
        onBack={() => setOpenId(undefined)}
      />
    );
  }

  const bytes = shown.reduce((sum, request) => sum + (request.encodedBytes ?? 0), 0);

  return (
    <>
      <div className="flex gap-2">
        <Input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder={t('debugger.network.filter')}
          aria-label={t('debugger.network.filter')}
          spellCheck={false}
          className="h-7"
        />
        <ButtonGroup aria-label={t('debugger.network.types')}>
          <Button
            type="button"
            size="sm"
            variant={isEveryTypeShown ? 'outline' : 'secondary'}
            aria-pressed={!isEveryTypeShown}
            onClick={() => setIsEveryTypeShown(false)}
          >
            {t('debugger.network.fetchOnly')}
          </Button>
          <Button
            type="button"
            size="sm"
            variant={isEveryTypeShown ? 'secondary' : 'outline'}
            aria-pressed={isEveryTypeShown}
            onClick={() => setIsEveryTypeShown(true)}
          >
            {t('debugger.network.everyType')}
          </Button>
        </ButtonGroup>
      </div>
      <RequestList network={network} requests={shown} hasAny={network.requests.size > 0} onOpen={setOpenId} />
      <footer className="flex items-center gap-2 border-t pt-2 text-muted-foreground">
        <span className="truncate tabular-nums">
          {t('debugger.network.summary', {
            shown: shown.length,
            total: network.requests.size,
            size: formatBytes(bytes),
          })}
        </span>
        <label
          htmlFor={keepId}
          className="ml-auto flex shrink-0 items-center gap-1.5"
          title={t('debugger.network.keepOnLoadTitle')}
        >
          <Checkbox
            id={keepId}
            checked={network.isKeptOnLoad}
            onCheckedChange={(checked) => network.keepOnLoad(checked === true)}
          />
          {t('debugger.network.keepOnLoad')}
        </label>
        <Button type="button" variant="ghost" size="xs" onClick={network.clear}>
          {t('debugger.network.clear')}
        </Button>
      </footer>
    </>
  );
}

type RequestListProps = {
  network: NetworkState;
  requests: readonly NetworkRequest[];
  hasAny: boolean;
  onOpen: (requestId: string) => void;
};

/**
 * Follows new requests at the end until the user scrolls up to read.
 */
function RequestList({ network, requests, hasAny, onOpen }: RequestListProps) {
  const { t } = useTranslation();
  const listRef = useRef<VListHandle>(null);
  const isAtEnd = useRef(true);

  useEffect(() => {
    if (isAtEnd.current && requests.length > 0) listRef.current?.scrollToIndex(requests.length - 1, { align: 'end' });
  }, [requests.length]);

  if (requests.length === 0) {
    return (
      <p className="flex-1 p-2 text-muted-foreground">
        {t(hasAny ? 'debugger.network.noMatch' : 'debugger.network.empty')}
      </p>
    );
  }

  function followEnd(offset: number) {
    const list = listRef.current;
    if (list !== null) isAtEnd.current = offset + list.viewportSize >= list.scrollSize - END_SLACK_PIXELS;
  }

  return (
    <VList ref={listRef} className="min-h-0 flex-1" onScroll={followEnd}>
      {requests.map((request) => (
        <RequestRow key={request.requestId} network={network} request={request} onOpen={onOpen} />
      ))}
    </VList>
  );
}

function neighborsOf(shown: readonly NetworkRequest[], requestId: string): Neighbors {
  const index = shown.findIndex((request) => request.requestId === requestId);
  if (index < 0) return { previousId: undefined, nextId: undefined };

  return { previousId: shown[index - 1]?.requestId, nextId: shown[index + 1]?.requestId };
}

type RequestRowProps = { network: NetworkState; request: NetworkRequest; onOpen: (requestId: string) => void };

function RequestRow({ network, request, onOpen }: RequestRowProps) {
  const { t } = useTranslation();
  const isError = isFailed(request);
  const milliseconds = durationMilliseconds(request);

  return (
    <CopyContextMenu network={network} request={request}>
      <button
        type="button"
        title={request.url}
        onClick={() => onOpen(request.requestId)}
        className="grid w-full grid-cols-[2.75rem_minmax(0,1fr)_auto] gap-x-2 rounded-md px-2 py-1.5 text-left hover:bg-accent"
      >
        <span className="pt-px font-mono text-[0.7rem] text-muted-foreground">{request.method}</span>
        <span className={cn('truncate font-medium', isError && 'text-destructive')}>
          {requestName(request.url)}
          {network.replayedIds.has(request.requestId) && (
            <span className="ml-1.5 font-normal text-[0.7rem] text-primary-ink">{t('debugger.network.replayed')}</span>
          )}
        </span>
        <span className={cn('font-mono tabular-nums', isError && 'text-destructive')}>
          {request.failure === undefined ? request.status : t('debugger.network.failed')}
        </span>
        <span className="col-start-2 truncate font-mono text-[0.7rem] text-muted-foreground">
          {requestPath(request.url)}
        </span>
        <span className="whitespace-nowrap text-muted-foreground tabular-nums">
          {milliseconds === undefined
            ? t('debugger.network.pending')
            : t('debugger.network.timing', { milliseconds, size: formatBytes(request.encodedBytes ?? 0) })}
        </span>
      </button>
    </CopyContextMenu>
  );
}
