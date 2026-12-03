import { cn } from 'cn';
import { useEffect, useId, useRef, useState } from 'react';
import { toast } from 'sonner';
import { VList, type VListHandle } from 'virtua';
import { type FileKind, saveTextAs } from '@/api/files.ts';
import { SearchInput } from '@/components/SearchInput.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Checkbox } from '@/components/ui/checkbox.tsx';
import {
  DropdownMenuCheckboxItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { errorText, t } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes } from '@/lib/format.ts';
import { version } from '../../../package.json';
import { CopyContextMenu } from './CopyMenu.tsx';
import { FilterMenu } from './FilterMenu.tsx';
import { harOf } from './har.ts';
import { type Neighbors, NetworkDetail } from './NetworkDetail.tsx';
import { NetworkMenu } from './NetworkMenu.tsx';
import {
  durationMilliseconds,
  isFailed,
  type NetworkRequest,
  requestName,
  requestPath,
  STATUS_FILTERS,
  type StatusFilter,
  textMatches,
  viewedRequests,
} from './network-requests.ts';
import { PANEL_FIELD, PANEL_FOOTER } from './panel-classes.ts';
import { useBodySearch } from './useBodySearch.ts';
import type { NetworkState } from './useNetwork.ts';

const END_SLACK_PIXELS = 24;

export type NetworkPanelProps = {
  network: NetworkState;
  mockedIds: ReadonlySet<string>;
  isPaused: boolean;
  onMock: (request: NetworkRequest) => void;
};

export function NetworkPanel({ network, mockedIds, isPaused, onMock }: NetworkPanelProps) {
  const { t } = useTranslation();
  const [filter, setFilter] = useState('');
  const [isEveryTypeShown, setIsEveryTypeShown] = useState(false);
  const [isToolboxShown, setIsToolboxShown] = useState(false);
  const [isBodySearched, setIsBodySearched] = useState(false);
  const [status, setStatus] = useState<StatusFilter>('all');
  const [openId, setOpenId] = useState<string>();
  const keepId = useId();
  const opened = openId === undefined ? undefined : network.requests.get(openId);
  const viewed = viewedRequests(network.requests, { isEveryTypeShown, isToolboxShown, status });
  const bodySearch = useBodySearch(network, viewed, isBodySearched ? filter : '');
  const shown = textMatches(viewed, filter, bodySearch.matches);
  const hiddenToolboxCount = isToolboxShown
    ? 0
    : [...network.requests.values()].filter((request) => request.isFromToolbox).length;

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
        <SearchInput
          value={filter}
          onValueChange={setFilter}
          placeholder={t('debugger.network.filter')}
          aria-label={t('debugger.network.filter')}
          className={PANEL_FIELD}
        />
        <FilterMenu label={t('debugger.network.types')} isNarrowed={!isEveryTypeShown}>
          <DropdownMenuRadioGroup
            value={isEveryTypeShown ? 'every' : 'fetch'}
            onValueChange={(value) => setIsEveryTypeShown(value === 'every')}
          >
            <DropdownMenuRadioItem value="fetch">{t('debugger.network.fetchOnly')}</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="every">{t('debugger.network.everyType')}</DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuCheckboxItem checked={isToolboxShown} onCheckedChange={setIsToolboxShown}>
            {t('debugger.network.toolboxShown')}
          </DropdownMenuCheckboxItem>
          <DropdownMenuCheckboxItem checked={isBodySearched} onCheckedChange={setIsBodySearched}>
            {t('debugger.network.searchBodies')}
          </DropdownMenuCheckboxItem>
        </FilterMenu>
        <NetworkMenu
          network={network}
          canExport={shown.length > 0}
          onExport={() => exportHar(network, shown, bodySearch.bodies)}
        />
      </div>
      <ToggleGroup
        type="single"
        variant="outline"
        size="sm"
        spacing={0}
        value={status}
        onValueChange={(value) => setStatus(STATUS_FILTERS.find((known) => known === value) ?? 'all')}
        aria-label={t('debugger.network.status')}
        className="self-start"
      >
        {STATUS_FILTERS.map((option) => (
          <ToggleGroupItem key={option} value={option} className="h-6 px-2 text-xs data-[state=on]:bg-selected">
            {t(`debugger.network.statuses.${option}`)}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <RequestList
        network={network}
        requests={shown}
        hasAny={network.requests.size > 0}
        rowActions={{ mockedIds, onOpen: setOpenId, onMock }}
      />
      <footer className={PANEL_FOOTER}>
        <span className="truncate tabular-nums">
          {t('debugger.network.summary', {
            shown: shown.length,
            total: network.requests.size,
            size: formatBytes(bytes),
          })}
          {hiddenToolboxCount > 0 && ` · ${t('debugger.network.toolboxHidden', { count: hiddenToolboxCount })}`}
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

type RowActions = {
  mockedIds: ReadonlySet<string>;
  onOpen: (requestId: string) => void;
  onMock: (request: NetworkRequest) => void;
};

type RequestListProps = {
  network: NetworkState;
  requests: readonly NetworkRequest[];
  hasAny: boolean;
  rowActions: RowActions;
};

/**
 * Follows new requests at the end until the user scrolls up to read.
 */
function RequestList({ network, requests, hasAny, rowActions }: RequestListProps) {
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
        <RequestRow key={request.requestId} network={network} request={request} actions={rowActions} />
      ))}
    </VList>
  );
}

const HAR_FILE: FileKind = { name: 'HAR', extensions: ['har'] };

const HAR_FILE_NAME = 'rede.har';

/**
 * Bodies already read for the search go along; the others are asked of the browser now.
 */
function exportHar(network: NetworkState, requests: readonly NetworkRequest[], known: ReadonlyMap<string, string>) {
  Promise.all(
    requests.map((request) =>
      known.has(request.requestId)
        ? Promise.resolve([request.requestId, known.get(request.requestId)] as const)
        : network
            .responseBody(request)
            .catch(() => undefined)
            .then((body) => [request.requestId, body] as const),
    ),
  )
    .then((found) => {
      const bodies = new Map(found.flatMap(([id, body]) => (body === undefined ? [] : [[id, body] as const])));
      return saveTextAs(HAR_FILE_NAME, HAR_FILE, JSON.stringify(harOf(requests, bodies, version), null, 2));
    })
    .then((path) => path !== undefined && toast.success(t('debugger.network.harExported'), { description: path }))
    .catch((error: unknown) => toast.error(t('debugger.network.harFailed'), { description: errorText(error) }));
}

function neighborsOf(shown: readonly NetworkRequest[], requestId: string): Neighbors {
  const index = shown.findIndex((request) => request.requestId === requestId);
  if (index < 0) return { previousId: undefined, nextId: undefined };

  return { previousId: shown[index - 1]?.requestId, nextId: shown[index + 1]?.requestId };
}

type RequestRowProps = { network: NetworkState; request: NetworkRequest; actions: RowActions };

function RequestRow({ network, request, actions }: RequestRowProps) {
  const { t } = useTranslation();
  const isError = isFailed(request);
  const milliseconds = durationMilliseconds(request);

  return (
    <CopyContextMenu network={network} request={request} onMock={() => actions.onMock(request)}>
      <button
        type="button"
        title={request.url}
        onClick={() => actions.onOpen(request.requestId)}
        className="grid w-full grid-cols-[2.75rem_minmax(0,1fr)_auto] gap-x-2 rounded-md px-2 py-1.5 text-left hover:bg-accent"
      >
        <span className="pt-px font-mono text-xs text-muted-foreground">{request.method}</span>
        <span className={cn('truncate font-medium', isError && 'text-destructive')}>
          {requestName(request.url)}
          {network.replayedIds.has(request.requestId) && (
            <span className="ml-1.5 font-normal text-xs text-primary-ink">{t('debugger.network.replayed')}</span>
          )}
          {actions.mockedIds.has(request.requestId) && (
            <span className="ml-1.5 font-normal text-xs text-edited">{t('debugger.network.mocked')}</span>
          )}
        </span>
        <span className={cn('font-mono tabular-nums', isError && 'text-destructive')}>
          {request.failure === undefined ? request.status : t('debugger.network.failed')}
        </span>
        <span className="col-start-2 truncate font-mono text-xs text-muted-foreground">{requestPath(request.url)}</span>
        <span className="whitespace-nowrap text-muted-foreground tabular-nums">
          {milliseconds === undefined
            ? t('debugger.network.pending')
            : t('debugger.network.timing', { milliseconds, size: formatBytes(request.encodedBytes ?? 0) })}
        </span>
      </button>
    </CopyContextMenu>
  );
}
