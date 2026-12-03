import { cn } from 'cn';
import { ChevronLeft, Copy, Trash2, X } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import { toast } from 'sonner';
import { HighlightedText } from '@/components/HighlightedText.tsx';
import { Button } from '@/components/ui/button.tsx';
import { Input } from '@/components/ui/input.tsx';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { ConfirmAction } from './ConfirmAction.tsx';
import { MockBodyEditor } from './MockBodyEditor.tsx';
import {
  doesRuleMatch,
  isResponseRule,
  isValidStatus,
  MOCK_METHODS,
  type MockHeader,
  type MockRule,
  methodLabel,
  partRanges,
  scriptInputOf,
} from './mock-rules.ts';
import { runMockScript } from './mock-script.ts';
import { hasReadableBody, type NetworkRequest, prettyBody, requestName } from './network-requests.ts';
import { PANEL_FIELD } from './panel-classes.ts';
import type { MocksState } from './useMocks.ts';
import type { NetworkState } from './useNetwork.ts';

const MAX_SHOWN_MATCHES = 5;

const MENU_GAP = 8;

const LABEL = 'mb-1 flex items-center justify-between text-[0.7rem] text-muted-foreground';

/**
 * The most recent first, as the user is most likely looking for what the page just did.
 */
function matchingRequests(network: NetworkState, rule: MockRule): NetworkRequest[] {
  const asOn = { ...rule, isOn: true };

  return [...network.requests.values()].filter((request) => doesRuleMatch(asOn, request.method, request.url)).reverse();
}

export type MockEditorProps = { rule: MockRule; mocks: MocksState; network: NetworkState };

export function MockEditor({ rule, mocks, network }: MockEditorProps) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState(rule);
  const [isExpanded, setIsExpanded] = useState(false);
  const [test, setTest] = useState<ScriptTest>();
  const isSaved = mocks.rules.some((kept) => kept.id === rule.id);
  const matches = matchingRequests(network, draft);
  const canSave = draft.urlPart.trim() !== '' && isValidStatus(draft.status);
  const change = (changed: Partial<MockRule>) => setDraft((current) => ({ ...current, ...changed }));

  useEffect(() => {
    if (!isExpanded) return;

    function collapseOnEscape(event: KeyboardEvent) {
      if (event.key === 'Escape') setIsExpanded(false);
    }

    window.addEventListener('keydown', collapseOnEscape);
    return () => window.removeEventListener('keydown', collapseOnEscape);
  }, [isExpanded]);

  function copyRealResponse() {
    const real = matches.find((request) => hasReadableBody(request) && !mocks.mockedIds.has(request.requestId));

    if (real === undefined) {
      toast.error(t('debugger.mocks.noRealResponse'));
      return;
    }
    network
      .responseBody(real)
      .then((body) => change({ body: prettyBody(body ?? '').text }))
      .catch((error: unknown) =>
        toast.error(t('debugger.mocks.noRealResponse'), {
          description: error instanceof Error ? error.message : String(error),
        }),
      );
  }

  /**
   * Runs the script on the last call the rule takes that the page really made, with its real answer when the rule
   * calls the API, as the next call would get it.
   */
  function testScript() {
    const request = matches.find((match) => !mocks.mockedIds.has(match.requestId)) ?? matches[0];
    if (request === undefined) {
      toast.error(t('debugger.mocks.test.noRequest'));
      return;
    }

    const name = requestName(request.url);
    const realBody = isResponseRule(draft) ? network.responseBody(request).catch(() => undefined) : undefined;

    Promise.resolve(realBody)
      .then((body) => runMockScript(draft.script, scriptInputOf(request, body)))
      .then((text) => setTest({ request: name, text: prettyBody(text).text, isFailed: false }))
      .catch((error: unknown) => setTest({ request: name, text: errorMessage(error), isFailed: true }));
  }

  function save() {
    mocks.save({ ...draft, urlPart: draft.urlPart.trim() });
    toast.success(t('debugger.mocks.saved'));
  }

  return (
    <>
      <div className="flex items-center gap-1.5">
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={t('debugger.mocks.back')}
          title={t('debugger.mocks.back')}
          onClick={mocks.closeEditor}
        >
          <ChevronLeft aria-hidden />
        </Button>
        <span className="truncate font-medium font-mono" title={draft.urlPart}>
          {rule.urlPart || t('debugger.mocks.untitled')}
        </span>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          className="ml-auto"
          disabled={!isSaved}
          aria-label={t('debugger.mocks.duplicate')}
          title={t('debugger.mocks.duplicate')}
          onClick={() => mocks.duplicate(draft)}
        >
          <Copy aria-hidden />
        </Button>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-0.5">
        {!isExpanded && (
          <>
            <UrlPartFields draft={draft} onChange={change} />
            <MatchList requests={matches} rule={draft} mockedIds={mocks.mockedIds} />
            <StatusFields draft={draft} onChange={change} />
          </>
        )}
        <MockBodyEditor
          draft={draft}
          onChange={change}
          onCopyRealResponse={copyRealResponse}
          onTest={testScript}
          scriptError={mocks.scriptErrors.get(rule.id)}
          isExpanded={isExpanded}
          onToggleExpanded={() => setIsExpanded((current) => !current)}
        />
        {test !== undefined && <TestResult test={test} onClose={() => setTest(undefined)} />}
        {!isExpanded && <HeaderRows headers={draft.headers} onChange={(headers) => change({ headers })} />}
      </div>
      <div className="flex items-center gap-2 border-t pt-2">
        {isSaved && (
          <ConfirmAction
            label={t('debugger.mocks.remove')}
            confirmLabel={t('debugger.mocks.confirmRemove')}
            cancelLabel={t('debugger.mocks.keep')}
            icon={<Trash2 aria-hidden className="size-3.5" />}
            onConfirm={() => mocks.remove(rule.id)}
          />
        )}
        <Button type="button" variant="outline" size="sm" className="ml-auto" onClick={mocks.closeEditor}>
          {t('debugger.mocks.cancel')}
        </Button>
        <Button type="button" size="sm" disabled={!canSave} onClick={save}>
          {t('debugger.mocks.save')}
        </Button>
      </div>
    </>
  );
}

type FieldsProps = { draft: MockRule; onChange: (changed: Partial<MockRule>) => void };

type ScriptTest = { request: string; text: string; isFailed: boolean };

const errorMessage = (error: unknown): string =>
  error instanceof Error ? `${error.name}: ${error.message}` : String(error);

function TestResult({ test, onClose }: { test: ScriptTest; onClose: () => void }) {
  const { t } = useTranslation();

  return (
    <section aria-label={t('debugger.mocks.test.title')} className="flex flex-col gap-1">
      <div className={LABEL}>
        <span className="truncate">{t('debugger.mocks.test.title', { request: test.request })}</span>
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          aria-label={t('debugger.mocks.test.close')}
          title={t('debugger.mocks.test.close')}
          onClick={onClose}
        >
          <X aria-hidden />
        </Button>
      </div>
      <pre
        className={cn(
          'max-h-60 overflow-auto rounded-md border p-2 font-mono text-xs',
          test.isFailed ? 'border-destructive/40 bg-destructive/10 text-destructive' : 'bg-muted/40',
        )}
      >
        {test.text || t('debugger.mocks.test.empty')}
      </pre>
    </section>
  );
}

function UrlPartFields({ draft, onChange }: FieldsProps) {
  const { t } = useTranslation();
  const urlPartId = useId();
  const anyLabel = t('debugger.mocks.anyMethod');

  return (
    <div>
      <label htmlFor={urlPartId} className={LABEL}>
        {t('debugger.mocks.urlPart')}
      </label>
      <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] gap-2">
        <Select
          value={draft.method}
          onValueChange={(method) => onChange({ method: MOCK_METHODS.find((known) => known === method) ?? 'ANY' })}
        >
          <SelectTrigger size="sm" aria-label={t('debugger.mocks.method')} className="w-full text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent position="popper" sideOffset={MENU_GAP}>
            {MOCK_METHODS.map((method) => (
              <SelectItem key={method} value={method} className="text-xs">
                {methodLabel({ method }, anyLabel)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Input
          id={urlPartId}
          value={draft.urlPart}
          onChange={(event) => onChange({ urlPart: event.target.value })}
          placeholder={t('debugger.mocks.urlPartPlaceholder')}
          spellCheck={false}
          className={`${PANEL_FIELD} font-mono`}
        />
      </div>
      <p className="mt-1 text-[0.7rem] text-muted-foreground">{t('debugger.mocks.urlPartHint')}</p>
    </div>
  );
}

type MatchListProps = { requests: readonly NetworkRequest[]; rule: MockRule; mockedIds: ReadonlySet<string> };

function MatchList({ requests, rule, mockedIds }: MatchListProps) {
  const { t } = useTranslation();
  const shown = requests.slice(0, MAX_SHOWN_MATCHES);

  return (
    <div className="overflow-hidden rounded-lg border">
      <div className="flex justify-between border-b bg-muted/40 px-2 py-1.5 text-[0.7rem] text-muted-foreground">
        <span>{t('debugger.mocks.matches')}</span>
        <span className="tabular-nums">{requests.length}</span>
      </div>
      {shown.length === 0 && <p className="px-2 py-1.5 text-muted-foreground">{t('debugger.mocks.noMatches')}</p>}
      {shown.map((request) => (
        <div
          key={request.requestId}
          title={request.url}
          className="grid grid-cols-[2.75rem_minmax(0,1fr)] gap-x-2 border-t px-2 py-1.5 font-mono first-of-type:border-t-0"
        >
          <span className="text-muted-foreground">{request.method}</span>
          <span className="truncate">
            <HighlightedText text={request.url} ranges={partRanges(request.url, rule.urlPart)} />
          </span>
          {mockedIds.has(request.requestId) && (
            <span className="col-start-2 font-sans text-edited">{t('debugger.network.mocked')}</span>
          )}
        </div>
      ))}
    </div>
  );
}

function StatusFields({ draft, onChange }: FieldsProps) {
  const { t } = useTranslation();
  const statusId = useId();
  const delayId = useId();
  const isStatusValid = isValidStatus(draft.status);

  return (
    <div className="grid grid-cols-2 gap-2">
      <div>
        <label htmlFor={statusId} className={LABEL}>
          {t('debugger.mocks.status')}
        </label>
        <Input
          id={statusId}
          type="number"
          value={Number.isNaN(draft.status) ? '' : draft.status}
          onChange={(event) => onChange({ status: Number.parseInt(event.target.value, 10) })}
          aria-invalid={!isStatusValid}
          className={`${PANEL_FIELD} font-mono`}
        />
        {!isStatusValid && <p className="mt-1 text-[0.7rem] text-destructive">{t('debugger.mocks.invalidStatus')}</p>}
      </div>
      <div>
        <label htmlFor={delayId} className={LABEL}>
          {t('debugger.mocks.delayLabel')}
        </label>
        <Input
          id={delayId}
          type="number"
          min={0}
          value={draft.delayMilliseconds}
          onChange={(event) => onChange({ delayMilliseconds: Math.max(0, Number(event.target.value) || 0) })}
          className={`${PANEL_FIELD} font-mono`}
        />
      </div>
    </div>
  );
}

type HeaderRowsProps = { headers: readonly MockHeader[]; onChange: (headers: MockHeader[]) => void };

function HeaderRows({ headers, onChange }: HeaderRowsProps) {
  const { t } = useTranslation();
  const changeAt = (index: number, changed: Partial<MockHeader>) =>
    onChange(headers.map((header, at) => (at === index ? { ...header, ...changed } : header)));

  return (
    <div>
      <div className={LABEL}>
        {t('debugger.mocks.headers')}
        <Button
          type="button"
          variant="link"
          size="xs"
          className="h-auto p-0 text-primary-ink"
          onClick={() => onChange([...headers, { name: '', value: '' }])}
        >
          {t('debugger.mocks.addHeader')}
        </Button>
      </div>
      <div className="flex flex-col gap-1">
        {headers.map((header, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: headers have no id and may repeat a name while typed.
          <div key={index} className="flex gap-1">
            <Input
              value={header.name}
              onChange={(event) => changeAt(index, { name: event.target.value })}
              aria-label={t('debugger.mocks.headerName')}
              spellCheck={false}
              className={`${PANEL_FIELD} font-mono`}
            />
            <Input
              value={header.value}
              onChange={(event) => changeAt(index, { value: event.target.value })}
              aria-label={t('debugger.mocks.headerValue')}
              spellCheck={false}
              className={`${PANEL_FIELD} font-mono`}
            />
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label={t('debugger.mocks.removeHeader')}
              title={t('debugger.mocks.removeHeader')}
              onClick={() => onChange(headers.filter((_, at) => at !== index))}
            >
              <X aria-hidden />
            </Button>
          </div>
        ))}
      </div>
    </div>
  );
}
