import { ChevronDown, ChevronLeft, ChevronUp, Copy, RotateCw } from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { toast } from 'sonner';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { useIsPageActive } from '@/components/page-activity.ts';
import { Badge } from '@/components/ui/badge.tsx';
import { Button } from '@/components/ui/button.tsx';
import { type MessageKey, t } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { formatBytes } from '@/lib/format.ts';
import { useSyntaxColors } from '../search/useSyntaxColors.ts';
import { BodyEditor } from './BodyEditor.tsx';
import { CopyMenu, copyToClipboard } from './CopyMenu.tsx';
import { durationMilliseconds, isFailed, type NetworkRequest, prettyBody } from './network-requests.ts';
import { SidebarSection } from './SidebarSection.tsx';
import type { NetworkState } from './useNetwork.ts';

const MAX_SHOWN_BODY_LINES = 2000;

type Body = { kind: 'loading' } | { kind: 'none' } | { kind: 'unavailable' } | { kind: 'text'; text: string };

const BODY_NOTES: Readonly<Record<Exclude<Body['kind'], 'text'>, MessageKey>> = {
  loading: 'debugger.network.loading',
  none: 'debugger.network.noBody',
  unavailable: 'debugger.network.unavailable',
};

export type NetworkDetailProps = {
  request: NetworkRequest;
  network: NetworkState;
  isPaused: boolean;
  neighbors: Neighbors;
  onOpen: (requestId: string) => void;
  onBack: () => void;
};

export function NetworkDetail({ request, network, isPaused, neighbors, onOpen, onBack }: NetworkDetailProps) {
  const { t } = useTranslation();
  const posted = useBody(request.hasPostData ? request.requestId : undefined, () => network.postData(request));
  const isFinished = request.finishedAt !== undefined && request.failure === undefined;
  const response = useBody(isFinished ? request.requestId : undefined, () => network.responseBody(request));
  const postedText = posted.kind === 'text' ? posted.text : undefined;
  const [isEditingBody, setIsEditingBody] = useState(false);
  const replay = useReplay(network, request, onOpen);
  const isBlocked = isPaused || replay.isSending;

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto">
      <DetailNavigation neighbors={neighbors} onOpen={onOpen} onBack={onBack} />
      <p className="break-all font-mono">
        {request.method} {request.url}
      </p>
      <RequestFacts request={request} isReplayed={network.replayedIds.has(request.requestId)} />
      <div className="flex flex-wrap gap-1.5">
        <ReplayButton
          isDisabled={isBlocked || (request.hasPostData && postedText === undefined)}
          isPaused={isPaused}
          onClick={() => (request.hasPostData ? setIsEditingBody(true) : replay.send(undefined))}
        />
        <CopyMenu network={network} request={request} />
      </div>
      <PostedBody
        hasPostData={request.hasPostData}
        posted={posted}
        isEditing={isEditingBody}
        isSending={isBlocked}
        onSend={replay.send}
        onCancel={() => setIsEditingBody(false)}
      />
      {isFinished && <BodySection title={t('debugger.network.response')} body={response} />}
      <HeaderSection
        id="network-response-headers"
        title={t('debugger.network.responseHeaders')}
        headers={request.responseHeaders}
      />
      <HeaderSection
        id="network-request-headers"
        title={t('debugger.network.requestHeaders')}
        headers={request.requestHeaders}
      />
    </div>
  );
}

type PostedBodyProps = {
  hasPostData: boolean;
  posted: Body;
  isEditing: boolean;
  isSending: boolean;
  onSend: (text: string) => void;
  onCancel: () => void;
};

function PostedBody({ hasPostData, posted, isEditing, isSending, onSend, onCancel }: PostedBodyProps) {
  if (!hasPostData) return null;
  if (!isEditing || posted.kind !== 'text') return <BodySection title={t('debugger.network.posted')} body={posted} />;

  return <BodyEditor initialText={posted.text} isSending={isSending} onSend={onSend} onCancel={onCancel} />;
}

export type Neighbors = { previousId: string | undefined; nextId: string | undefined };

const NEIGHBOR_KEYS: Readonly<Record<string, keyof Neighbors>> = { ArrowUp: 'previousId', ArrowDown: 'nextId' };

const isTyping = (target: EventTarget | null): boolean =>
  target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA'].includes(target.tagName));

type DetailNavigationProps = { neighbors: Neighbors; onOpen: (requestId: string) => void; onBack: () => void };

/**
 * ↑ and ↓ walk the list while focus is in the detail, or nowhere after the clicked row went away.
 */
function DetailNavigation({ neighbors, onOpen, onBack }: DetailNavigationProps) {
  const { t } = useTranslation();
  const navigationRef = useRef<HTMLDivElement>(null);
  const isActive = useIsPageActive();
  const openNeighbor = useEffectEvent((event: KeyboardEvent) => {
    const side = NEIGHBOR_KEYS[event.key];
    const neighbor = side === undefined ? undefined : neighbors[side];
    const isFocusHere =
      document.activeElement === document.body ||
      navigationRef.current?.parentElement?.contains(document.activeElement) === true;

    if (!isActive || neighbor === undefined || !isFocusHere || isTyping(event.target)) return;
    event.preventDefault();
    onOpen(neighbor);
  });

  useEffect(() => {
    window.addEventListener('keydown', openNeighbor);
    return () => window.removeEventListener('keydown', openNeighbor);
  }, []);

  return (
    <div ref={navigationRef} className="flex items-center gap-1">
      <Button type="button" variant="ghost" size="xs" onClick={onBack} className="text-muted-foreground">
        <ChevronLeft aria-hidden />
        {t('debugger.network.back')}
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        disabled={neighbors.previousId === undefined}
        onClick={() => neighbors.previousId !== undefined && onOpen(neighbors.previousId)}
        aria-label={t('debugger.network.previous')}
        title={t('debugger.network.previous')}
        className="ml-auto"
      >
        <ChevronUp aria-hidden />
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        disabled={neighbors.nextId === undefined}
        onClick={() => neighbors.nextId !== undefined && onOpen(neighbors.nextId)}
        aria-label={t('debugger.network.next')}
        title={t('debugger.network.next')}
      >
        <ChevronDown aria-hidden />
      </Button>
    </div>
  );
}

/**
 * Opens the new request once the browser has sent it.
 */
function useReplay(network: NetworkState, request: NetworkRequest, onOpen: (requestId: string) => void) {
  const { errorText } = useTranslation();
  const [isSending, setIsSending] = useState(false);

  function send(body: string | undefined) {
    setIsSending(true);
    network
      .replay(request, body)
      .then(onOpen)
      .catch((error: unknown) => toast.error(t('debugger.network.replayFailed'), { description: errorText(error) }))
      .finally(() => setIsSending(false));
  }

  return { isSending, send };
}

type ReplayButtonProps = { isDisabled: boolean; isPaused: boolean; onClick: () => void };

function ReplayButton({ isDisabled, isPaused, onClick }: ReplayButtonProps) {
  return (
    <Button
      type="button"
      variant="outline"
      size="xs"
      disabled={isDisabled}
      title={t(isPaused ? 'debugger.network.replayPaused' : 'debugger.network.replayTitle')}
      onClick={onClick}
    >
      <RotateCw aria-hidden />
      {t('debugger.network.replay')}
    </Button>
  );
}

/**
 * Loads once per key; an undefined key means there is nothing to load yet.
 */
function useBody(key: string | undefined, load: () => Promise<string | undefined>): Body {
  const [loaded, setLoaded] = useState<{ key: string; body: Body }>();
  const loadBody = useEffectEvent(load);

  useEffect(() => {
    if (key === undefined) return;

    let isCurrent = true;
    loadBody()
      .then((text) => {
        if (isCurrent) setLoaded({ key, body: text === undefined ? { kind: 'none' } : { kind: 'text', text } });
      })
      .catch(() => {
        if (isCurrent) setLoaded({ key, body: { kind: 'unavailable' } });
      });

    return () => {
      isCurrent = false;
    };
  }, [key]);

  return loaded?.key === key && loaded !== undefined ? loaded.body : { kind: 'loading' };
}

function RequestFacts({ request, isReplayed }: { request: NetworkRequest; isReplayed: boolean }) {
  const { t } = useTranslation();
  const milliseconds = durationMilliseconds(request);
  const variant = isFailed(request) ? 'destructive' : 'secondary';

  return (
    <div className="flex flex-wrap gap-1.5">
      {request.failure === undefined ? (
        <Badge variant={variant}>
          {request.status === undefined ? t('debugger.network.pending') : `${request.status} ${request.statusText}`}
        </Badge>
      ) : (
        <Badge variant="destructive">{t('debugger.network.failure', { reason: request.failure })}</Badge>
      )}
      {milliseconds !== undefined && (
        <Badge variant="secondary">{t('debugger.network.duration', { milliseconds })}</Badge>
      )}
      {request.encodedBytes !== undefined && <Badge variant="secondary">{formatBytes(request.encodedBytes)}</Badge>}
      <Badge variant="secondary">{request.resourceType}</Badge>
      {isReplayed && <Badge>{t('debugger.network.replayed')}</Badge>}
    </div>
  );
}

function BodySection({ title, body }: { title: string; body: Body }) {
  return (
    <section aria-label={title} className="flex flex-col gap-1">
      <div className="flex items-center gap-1 font-medium text-muted-foreground">
        <span className="truncate">{title}</span>
        {body.kind === 'text' && <CopyButton text={body.text} label={t('debugger.network.copy')} />}
      </div>
      {body.kind === 'text' ? (
        <BodyText text={body.text} />
      ) : (
        <p className="text-muted-foreground">{t(BODY_NOTES[body.kind])}</p>
      )}
    </section>
  );
}

/**
 * JSON is indented and colored; copying still takes the text exactly as it came.
 */
function BodyText({ text }: { text: string }) {
  const pretty = prettyBody(text);
  const allLines = pretty.text.split('\n');
  const lines = allLines.slice(0, MAX_SHOWN_BODY_LINES);
  const colored = useSyntaxColors(pretty.isJson ? 'body.json' : undefined, lines);

  if (text === '') return <p className="text-muted-foreground">{t('debugger.network.emptyBody')}</p>;

  return (
    <div className="overflow-x-auto rounded-md border bg-background p-2 font-mono leading-relaxed">
      {lines.map((line, index) => {
        const number = index + 1;
        return (
          <div key={number} className="whitespace-pre">
            <HighlightedText text={line} ranges={[]} tokens={colored?.[index]} />
          </div>
        );
      })}
      {allLines.length > lines.length && (
        <p className="pt-1 font-sans text-muted-foreground">
          {t('debugger.network.bodyCut', { count: MAX_SHOWN_BODY_LINES })}
        </p>
      )}
    </div>
  );
}

type HeaderSectionProps = { id: string; title: string; headers: Readonly<Record<string, string>> };

function HeaderSection({ id, title, headers }: HeaderSectionProps) {
  const entries = Object.entries(headers);

  return (
    <SidebarSection id={id} title={title} count={entries.length}>
      <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 font-mono">
        {entries.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="truncate" title={value}>
              {value}
            </dd>
          </div>
        ))}
      </dl>
    </SidebarSection>
  );
}

function CopyButton({ text, label }: { text: string; label: string }) {
  return (
    <Button type="button" variant="outline" size="xs" onClick={() => copyToClipboard(text)}>
      <Copy aria-hidden />
      {label}
    </Button>
  );
}
