import { useRef, useState } from 'react';
import { useStoredList } from '@/components/useStoredList.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { isRecordOf } from '@/lib/stored-value.ts';
import { showCommandFailure as showFailure } from './command-failure.ts';
import {
  completeRule,
  headerValue,
  isMockRule,
  isResponseRule,
  type MockRule,
  mockPatterns,
  responseHeadersOf,
  ruleFor,
  withRuleMoved,
} from './mock-rules.ts';
import { headerRecord, parsedBody, runMockScript } from './mock-script.ts';
import { base64Of } from './script-overrides.ts';
import { type FetchPaused, isPausedBeforeSending, responseTextOf, type SetFetchPatterns } from './useFetchPatterns.ts';

const RULES_KEY = 'toolbox.debugger.mocks';

const IS_MOCKING_KEY = 'toolbox.debugger.isMocking';

const HITS_KEY = 'toolbox.debugger.mockHits';

const SCRIPT_FAILED_STATUS = 500;

const isHitCounts = isRecordOf((value): value is number => typeof value === 'number');

type Call = (method: string, params?: object) => Promise<unknown>;

const wait = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/**
 * The rules belong to the app, not to a page: they answer in whatever tab is attached, on any site. Paused requests
 * reach the handler the connection was made with, so the rules in force are read from a ref.
 */
export function useMocks(call: Call, setPatterns: SetFetchPatterns) {
  const { list: stored, update } = useStoredList(RULES_KEY, isMockRule);
  const rules = stored.map(completeRule);
  const [isMocking, setIsMocking] = useState(() => readStored(IS_MOCKING_KEY) !== 'false');
  const [hits, setHits] = useStoredValue<Readonly<Record<string, number>>>(HITS_KEY, {}, isHitCounts);
  const [mockedIds, setMockedIds] = useState<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = useState<MockRule>();
  const [scriptErrors, setScriptErrors] = useState<ReadonlyMap<string, string>>(new Map());
  const inForce = useRef<readonly MockRule[]>([]);
  const isAttached = useRef(false);

  function sync(nextRules: readonly MockRule[], nextIsMocking: boolean) {
    inForce.current = nextIsMocking ? nextRules : [];
    if (isAttached.current) setPatterns('mocks', mockPatterns(inForce.current)).catch(showFailure);
  }

  function changeRules(change: (current: MockRule[]) => MockRule[]) {
    const next = change(rules);

    update(() => next);
    sync(next, isMocking);
  }

  function noteScriptError(id: string, message: string | undefined) {
    setScriptErrors((current) => {
      const next = new Map(current);

      if (message === undefined) next.delete(id);
      else next.set(id, message);
      return next;
    });
  }

  async function scriptAnswer(rule: MockRule, paused: FetchPaused, realBody: string | undefined) {
    try {
      const body = await runMockScript(rule.script, {
        method: paused.request.method,
        url: paused.request.url,
        requestHeaders: paused.request.headers,
        requestBody: parsedBody(paused.request.postData),
        responseHeaders: headerRecord(paused.responseHeaders ?? []),
        responseBody: parsedBody(realBody),
      });

      noteScriptError(rule.id, undefined);
      return { status: rule.status, body };
    } catch (error) {
      const message = error instanceof Error ? `${error.name}: ${error.message}` : String(error);

      noteScriptError(rule.id, message);
      return { status: SCRIPT_FAILED_STATUS, body: message };
    }
  }

  async function answerOf(rule: MockRule, paused: FetchPaused) {
    if (rule.bodyMode === 'json') return { status: rule.status, body: rule.body };

    const realBody = isResponseRule(rule) ? await responseTextOf(call, paused.requestId) : undefined;

    return scriptAnswer(rule, paused, realBody);
  }

  async function answer(rule: MockRule, paused: FetchPaused) {
    if (rule.delayMilliseconds > 0) await wait(rule.delayMilliseconds);
    const { status, body } = await answerOf(rule, paused);
    const origin = headerValue(paused.request.headers, 'origin');
    const { networkId } = paused;

    await call('Fetch.fulfillRequest', {
      requestId: paused.requestId,
      responseCode: status,
      responseHeaders: responseHeadersOf(rule, origin, paused.responseHeaders),
      body: base64Of(body),
    });
    setHits((current) => ({ ...current, [rule.id]: (current[rule.id] ?? 0) + 1 }));
    if (networkId !== undefined) setMockedIds((current) => new Set(current).add(networkId));
  }

  /**
   * False when the pause is not the rules' to answer: a response paused for an edited script.
   */
  async function serve(paused: FetchPaused): Promise<boolean> {
    const isBeforeSending = isPausedBeforeSending(paused);
    const rule = ruleFor(inForce.current, paused.request.method, paused.request.url);
    const isRuleStage = rule !== undefined && isResponseRule(rule) !== isBeforeSending;

    if (isRuleStage) {
      await answer(rule, paused);
      return true;
    }
    if (isBeforeSending) await call('Fetch.continueRequest', { requestId: paused.requestId });
    return isBeforeSending;
  }

  return {
    rules,
    isMocking,
    hits,
    mockedIds,
    scriptErrors,
    editing,
    edit: setEditing,
    closeEditor: () => setEditing(undefined),
    save: (rule: MockRule) => {
      const isNew = !rules.some((kept) => kept.id === rule.id);

      changeRules((current) =>
        isNew ? [...current, rule] : current.map((kept) => (kept.id === rule.id ? rule : kept)),
      );
      noteScriptError(rule.id, undefined);
      setEditing(undefined);
    },
    remove: (id: string) => {
      changeRules((current) => current.filter((kept) => kept.id !== id));
      setHits(({ [id]: _removed, ...kept }) => kept);
      setEditing(undefined);
    },
    add: (added: readonly MockRule[]) => changeRules((current) => [...current, ...added]),
    /**
     * The copy starts off, right below the rule, so it never answers before it is changed.
     */
    duplicate: (rule: MockRule) => {
      const copy = { ...rule, id: crypto.randomUUID(), isOn: false };

      changeRules((current) =>
        withRuleMoved([...current, copy], copy.id, current.findIndex((kept) => kept.id === rule.id) + 1),
      );
      setEditing(copy);
    },
    move: (id: string, targetIndex: number) => changeRules((current) => withRuleMoved(current, id, targetIndex)),
    switchRule: (id: string, isOn: boolean) =>
      changeRules((current) => current.map((kept) => (kept.id === id ? { ...kept, isOn } : kept))),
    changeMocking: (isOn: boolean) => {
      setIsMocking(isOn);
      writeStored(IS_MOCKING_KEY, String(isOn));
      sync(rules, isOn);
    },
    start: () => {
      isAttached.current = true;
      inForce.current = isMocking ? rules : [];
      return setPatterns('mocks', mockPatterns(inForce.current));
    },
    stop: () => {
      isAttached.current = false;
      setMockedIds(new Set());
    },
    serve,
  };
}

export type MocksState = ReturnType<typeof useMocks>;
