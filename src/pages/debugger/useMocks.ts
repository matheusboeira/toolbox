import { useRef, useState } from 'react';
import { useStoredList } from '@/components/useStoredList.ts';
import { useStoredValue } from '@/components/useStoredValue.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { isRecordOf } from '@/lib/stored-value.ts';
import { showCommandFailure as showFailure } from './command-failure.ts';
import { headerValue, isMockRule, type MockRule, mockPatterns, responseHeadersOf, ruleFor } from './mock-rules.ts';
import { base64Of } from './script-overrides.ts';
import type { FetchPaused, SetFetchPatterns } from './useFetchPatterns.ts';

const RULES_KEY = 'toolbox.debugger.mocks';

const IS_MOCKING_KEY = 'toolbox.debugger.isMocking';

const HITS_KEY = 'toolbox.debugger.mockHits';

const isHitCounts = isRecordOf((value): value is number => typeof value === 'number');

type Call = (method: string, params?: object) => Promise<unknown>;

const wait = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/**
 * The rules belong to the app, not to a page: they answer in whatever tab is attached, on any site. Paused requests
 * reach the handler the connection was made with, so the rules in force are read from a ref.
 */
export function useMocks(call: Call, setPatterns: SetFetchPatterns) {
  const { list: rules, update } = useStoredList(RULES_KEY, isMockRule);
  const [isMocking, setIsMocking] = useState(() => readStored(IS_MOCKING_KEY) !== 'false');
  const [hits, setHits] = useStoredValue<Readonly<Record<string, number>>>(HITS_KEY, {}, isHitCounts);
  const [mockedIds, setMockedIds] = useState<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = useState<MockRule>();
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

  async function serve({ requestId, networkId, request }: FetchPaused) {
    const rule = ruleFor(inForce.current, request.method, request.url);

    if (rule === undefined) {
      await call('Fetch.continueRequest', { requestId });
      return;
    }
    if (rule.delayMilliseconds > 0) await wait(rule.delayMilliseconds);
    await call('Fetch.fulfillRequest', {
      requestId,
      responseCode: rule.status,
      responseHeaders: responseHeadersOf(rule, headerValue(request.headers, 'origin')),
      body: base64Of(rule.body),
    });
    setHits((current) => ({ ...current, [rule.id]: (current[rule.id] ?? 0) + 1 }));
    if (networkId !== undefined) setMockedIds((current) => new Set(current).add(networkId));
  }

  return {
    rules,
    isMocking,
    hits,
    mockedIds,
    editing,
    edit: setEditing,
    closeEditor: () => setEditing(undefined),
    save: (rule: MockRule) => {
      const isNew = !rules.some((kept) => kept.id === rule.id);

      changeRules((current) =>
        isNew ? [...current, rule] : current.map((kept) => (kept.id === rule.id ? rule : kept)),
      );
      setEditing(undefined);
    },
    remove: (id: string) => {
      changeRules((current) => current.filter((kept) => kept.id !== id));
      setEditing(undefined);
    },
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
