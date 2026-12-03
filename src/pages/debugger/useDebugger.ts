import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { type Browser, connectBrowser, disconnectBrowser, type Profile, sendToBrowser } from '@/api/debugger.ts';
import { useStoredList } from '@/components/useStoredList.ts';
import { errorText, t } from '@/i18n/translate.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { type CdpClient, type CdpEvent, createCdpClient } from './cdp.ts';
import { showCommandFailure as showFailure } from './command-failure.ts';
import { type LogPlace, valueText } from './console-entries.ts';
import {
  asExpression,
  callArgument,
  type ExceptionDetails,
  exceptionMessage,
  SET_PROPERTY,
  type VariableOwner,
} from './edit-value.ts';
import { localTab, originOf } from './local-tab.ts';
import { TOOLBOX_FRAGMENT } from './network-requests.ts';
import type { CallFrame, EvaluateResult, Paused, PropertyDescriptor, ScriptParsed, TargetInfo } from './protocol.ts';
import {
  type Breakpoint,
  type BreakpointRule,
  breakpointCondition,
  breakpointKey,
  breakpointTarget,
  describeValue,
  isBreakpoint,
  isBreakpointOn,
  isExpandable,
  type LoadedScript,
  type RemoteValue,
  type Source,
  sourceLine,
  sourceLines,
  withBreakpointRule,
} from './scripts.ts';
import { inlineSourceMap, parseSourceMap, resolveSource } from './source-map.ts';
import { type PauseReason, pauseReasonOf, type StepStart, shouldStepAgain } from './stepping.ts';
import { useConsole } from './useConsole.ts';
import { type FetchPaused, useFetchPatterns } from './useFetchPatterns.ts';
import { useLineEdits } from './useLineEdits.ts';
import { useMocks } from './useMocks.ts';
import { useNetwork } from './useNetwork.ts';

const SOURCES_FLUSH_MILLISECONDS = 150;

const LIBRARY_PATTERNS = ['/node_modules/'];

const LAST_ORIGIN_KEY = 'toolbox.debugger.lastOrigin';

const BREAKPOINTS_ACTIVE_KEY = 'toolbox.debugger.areBreakpointsActive';

export const STEPS = ['resume', 'stepOver', 'stepInto', 'stepOut'] as const;

export type Status = 'disconnected' | 'connecting' | 'connected';

export type Tab = { targetId: string; title: string; url: string };

export type Frame = { callFrameId: string; name: string; sourceUrl: string; line: number; callFrame: CallFrame };

/**
 * `objectId` is set when the value is an object that can be opened.
 */
export type Variable = { name: string; value: string; objectId: string | undefined };

/**
 * `scopeNumber` is the scope's place in the frame's whole scope chain, which the browser asks for when editing.
 */
export type ScopeVariables = { id: string; type: string; scopeNumber: number; variables: Variable[] };

type Evaluated = { result: RemoteValue; exceptionDetails?: ExceptionDetails };

type Session = { client: CdpClient; sessionId: string | undefined };

export function useDebugger() {
  const [status, setStatus] = useState<Status>('disconnected');
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [tabId, setTabId] = useState<string>();
  const [sources, setSources] = useState<ReadonlyMap<string, Source>>(new Map());
  const { list: breakpoints, update: updateBreakpoints } = useStoredList('toolbox.debugger.breakpoints', isBreakpoint);
  const [placedIds, setPlacedIds] = useState<ReadonlyMap<string, string>>(new Map());
  const [frames, setFrames] = useState<Frame[]>();
  const [frameIndex, setFrameIndex] = useState(0);
  const [pauseReason, setPauseReason] = useState<PauseReason>('pause');
  const [scopes, setScopes] = useState<ScopeVariables[]>([]);
  const [areBreakpointsActive, setAreBreakpointsActive] = useState(
    () => readStored(BREAKPOINTS_ACTIVE_KEY) !== 'false',
  );
  const session = useRef<Session>(undefined);
  const scripts = useRef(new Map<string, LoadedScript>());
  const pendingSources = useRef(new Map<string, Source>());
  const flushTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const placing = useRef(new Set<string>());
  const stepStart = useRef<StepStart>(undefined);
  const lastCommand = useRef<string>(undefined);
  const isReloading = useRef(false);
  const frame = frames?.[frameIndex];

  useEffect(() => () => void disconnectBrowser().catch(showFailure), []);

  useEffect(() => {
    let isCurrent = true;

    if (frame === undefined) {
      setScopes([]);
      return;
    }

    loadScopes(session.current, frame)
      .then((loaded) => {
        if (isCurrent) setScopes(loaded);
      })
      .catch(showFailure);

    return () => {
      isCurrent = false;
    };
  }, [frame]);

  useEffect(() => {
    const waiting = breakpoints.filter(
      (breakpoint) =>
        isBreakpointOn(breakpoint) &&
        sources.has(breakpoint.sourceUrl) &&
        !placedIds.has(breakpointKey(breakpoint)) &&
        !placing.current.has(breakpointKey(breakpoint)),
    );

    for (const breakpoint of waiting) {
      const key = breakpointKey(breakpoint);
      const source = sources.get(breakpoint.sourceUrl);
      const script = source && scripts.current.get(source.scriptId);
      const target = script && source && breakpointTarget(script, source, breakpoint.line);

      if (target === undefined) {
        toast.error(t('debugger.noCodeHere'));
        updateBreakpoints((current) => current.filter((kept) => breakpointKey(kept) !== key));
        continue;
      }

      const condition = breakpointCondition(breakpoint);
      placing.current.add(key);
      callOn(session.current, 'Debugger.setBreakpointByUrl', {
        ...target,
        ...(condition === undefined ? {} : { condition }),
      })
        .then((placed) => {
          const placedAt = { ...breakpoint, line: target.line };
          const { breakpointId } = placed as { breakpointId: string };

          setPlacedIds((current) => new Map([...current, [breakpointKey(placedAt), breakpointId]]));
          updateBreakpoints((current) => movedBreakpoint(current, key, placedAt));
        })
        .catch(showFailure)
        .finally(() => placing.current.delete(key));
    }
  }, [breakpoints, sources, placedIds, updateBreakpoints]);

  const call = (method: string, params: object = {}): Promise<unknown> => callOn(session.current, method, params);
  const network = useNetwork(call);
  const browserConsole = useConsole();
  const fetchPatterns = useFetchPatterns(call);
  const lineEditing = useLineEdits(sources, {
    call,
    fetchInPage,
    scripts,
    setSources,
    setFetchPatterns: fetchPatterns.set,
  });
  const mocks = useMocks(call, fetchPatterns.set);

  async function connect(browser: Browser, profile: Profile) {
    const client = createCdpClient(sendToBrowser, handleEvent);

    setStatus('connecting');
    try {
      await connectBrowser(browser, profile, readStored(LAST_ORIGIN_KEY), (event) =>
        event.type === 'message' ? client.receive(event.text) : closed(client),
      );
    } catch (error) {
      setStatus('disconnected');
      toast.error(t('debugger.connectFailed'), { description: errorText(error) });
      return;
    }

    session.current = { client, sessionId: undefined };
    setStatus('connected');
    const local = localTab(await refreshTabs(), readStored(LAST_ORIGIN_KEY));
    if (local !== undefined) await attach(local.targetId);
  }

  function closed(client: CdpClient) {
    client.failAll('connection-closed');
    session.current = undefined;
    resetPage();
    network.watch(undefined);
    setTabs([]);
    setTabId(undefined);
    setStatus('disconnected');
  }

  function resetPage() {
    scripts.current = new Map();
    pendingSources.current = new Map();
    setSources(new Map());
    placing.current = new Set();
    stepStart.current = undefined;
    setPlacedIds(new Map());
    setFrames(undefined);
    lineEditing.reset();
    browserConsole.clear();
    fetchPatterns.clear();
    mocks.stop();
  }

  async function refreshTabs(): Promise<Tab[]> {
    const current = session.current;
    if (current === undefined) return [];

    const { targetInfos } = (await current.client.call('Target.getTargets')) as { targetInfos: TargetInfo[] };
    const pages = targetInfos.filter((target) => target.type === 'page' && !target.url.startsWith('devtools://'));

    setTabs(pages);
    return pages;
  }

  async function attach(targetId: string) {
    const current = session.current;
    if (current === undefined) return;

    if (current.sessionId !== undefined) {
      await current.client.call('Target.detachFromTarget', { sessionId: current.sessionId });
    }

    resetPage();
    setTabId(targetId);
    network.watch(targetId);
    const attached = (await current.client.call('Target.attachToTarget', { targetId, flatten: true })) as {
      sessionId: string;
    };

    session.current = { ...current, sessionId: attached.sessionId };
    const { targetInfo } = (await current.client.call('Target.getTargetInfo', { targetId })) as {
      targetInfo: TargetInfo;
    };
    writeStored(LAST_ORIGIN_KEY, originOf(targetInfo.url) ?? '');
    await mocks.start().catch(showFailure);
    await lineEditing.restore(originOf(targetInfo.url)).catch(showFailure);
    await call('Network.enable');
    await network.applySpeed();
    await call('Runtime.enable');
    await call('Log.enable');
    await call('Debugger.enable');
    if (readStored(BREAKPOINTS_ACTIVE_KEY) === 'false') await call('Debugger.setBreakpointsActive', { active: false });
    await call('Debugger.setBlackboxPatterns', { patterns: LIBRARY_PATTERNS });
  }

  function handleEvent(event: CdpEvent) {
    if (event.sessionId === undefined || event.sessionId !== session.current?.sessionId) return;

    if (network.receive(event.method, event.params)) {
      lineEditing.pageLoaded();
      browserConsole.clear();
    }
    if (browserConsole.receive(event.method, event.params)) return;

    const handlers: Readonly<Record<string, (params: never) => void>> = {
      'Debugger.scriptParsed': (params: ScriptParsed) => void loadScript(params).catch(showFailure),
      'Debugger.paused': paused,
      'Debugger.resumed': () => setFrames(undefined),
      'Fetch.requestPaused': (params: FetchPaused) => void servePaused(params).catch(showFailure),
    };

    handlers[event.method]?.(event.params as never);
  }

  async function servePaused(paused: FetchPaused) {
    if (!(await mocks.serve(paused))) await lineEditing.serveRequest(paused);
  }

  async function loadScript({ scriptId, url, sourceMapURL }: ScriptParsed) {
    const script: LoadedScript = { scriptId, url, sources: [], encodedMappings: undefined };

    scripts.current.set(scriptId, script);
    lineEditing.noteScript(url, sourceMapURL);
    if (!url || !sourceMapURL) return;

    const text = inlineSourceMap(sourceMapURL) ?? (await fetchInPage(new URL(sourceMapURL, url).href));
    const map = text ? parseSourceMap(text) : undefined;
    if (map === undefined) return;

    script.sources = map.sources.map((source) => resolveSource(source, map.sourceRoot, url));
    script.encodedMappings = map.mappings;
    addSources(sourceLines(script, map.sourcesContent));
  }

  /**
   * The page fetches its own maps, so the dev server's CORS rules never come into play.
   */
  async function fetchInPage(url: string): Promise<string> {
    const marked = new URL(url);
    marked.hash = TOOLBOX_FRAGMENT;
    const expression = `fetch(${JSON.stringify(marked.href)}).then((response) => (response.ok ? response.text() : ''))`;
    const { result } = (await call('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    })) as EvaluateResult;

    return typeof result.value === 'string' ? result.value : '';
  }

  function addSources(added: readonly Source[]) {
    for (const source of added) pendingSources.current.set(source.url, source);
    if (flushTimer.current !== undefined) return;

    flushTimer.current = setTimeout(() => {
      const batch = pendingSources.current;

      flushTimer.current = undefined;
      pendingSources.current = new Map();
      lineEditing.sourcesLoaded(batch);
    }, SOURCES_FLUSH_MILLISECONDS);
  }

  function paused({ callFrames, reason, hitBreakpoints = [] }: Paused) {
    const mapped = callFrames.map(frameOf);
    const start = stepStart.current;
    const top = mapped[0];

    if (start !== undefined && top !== undefined) {
      const pausedAt = { ...top, depth: mapped.length, hasHitBreakpoint: hitBreakpoints.length > 0 };

      if (shouldStepAgain(start, pausedAt)) {
        start.repeats += 1;
        call(`Debugger.${start.kind}`).catch(showFailure);
        return;
      }
    }

    stepStart.current = undefined;
    setPauseReason(pauseReasonOf(reason, hitBreakpoints.length > 0, lastCommand.current));
    lastCommand.current = undefined;
    setFrames(mapped);
    setFrameIndex(0);
    void ensureGeneratedSource(callFrames[0]).catch(showFailure);
    void getCurrentWindow().setFocus().catch(showFailure);
  }

  /**
   * The original line a message came from, when its file is one the code view can show.
   */
  function logSource(place: LogPlace | undefined): { sourceUrl: string; line: number } | undefined {
    if (place === undefined) return undefined;

    const script = place.scriptId === undefined ? undefined : scripts.current.get(place.scriptId);
    const located = script
      ? sourceLine(script, { line: place.line, column: place.column })
      : { sourceUrl: place.url, line: place.line };
    return sources.has(located.sourceUrl) ? located : undefined;
  }

  function frameOf(callFrame: CallFrame): Frame {
    const { scriptId, lineNumber, columnNumber = 0 } = callFrame.location;
    const script = scripts.current.get(scriptId);
    const location = script
      ? sourceLine(script, { line: lineNumber, column: columnNumber })
      : { sourceUrl: callFrame.url, line: lineNumber };

    return { callFrameId: callFrame.callFrameId, name: callFrame.functionName, ...location, callFrame };
  }

  async function ensureGeneratedSource(callFrame: CallFrame | undefined) {
    const script = callFrame && scripts.current.get(callFrame.location.scriptId);
    if (script === undefined || script.encodedMappings !== undefined) return;

    const { scriptSource } = (await call('Debugger.getScriptSource', { scriptId: script.scriptId })) as {
      scriptSource: string;
    };

    addSources([
      { url: script.url, scriptId: script.scriptId, sourceIndex: undefined, lines: scriptSource.split('\n') },
    ]);
  }

  async function toggleBreakpoint(sourceUrl: string, line: number) {
    const key = breakpointKey({ sourceUrl, line });

    if (!breakpoints.some((breakpoint) => breakpointKey(breakpoint) === key)) {
      updateBreakpoints((current) => [...current, { sourceUrl, line }]);
      return;
    }

    updateBreakpoints((current) => current.filter((breakpoint) => breakpointKey(breakpoint) !== key));
    await unplace([key]);
  }

  async function unplace(keys: readonly string[]) {
    const placed = keys.flatMap((key) => {
      const placedId = placedIds.get(key);
      return placedId === undefined ? [] : [placedId];
    });

    setPlacedIds((current) => new Map([...current].filter(([placedKey]) => !keys.includes(placedKey))));
    await Promise.all(placed.map((breakpointId) => call('Debugger.removeBreakpoint', { breakpointId })));
  }

  /**
   * A breakpoint turned off stays in the list but leaves the browser; turned on, the placement effect puts it back.
   */
  async function switchBreakpoint(breakpoint: Breakpoint, isOn: boolean) {
    const key = breakpointKey(breakpoint);

    updateBreakpoints((current) => current.map((kept) => (breakpointKey(kept) === key ? { ...kept, isOn } : kept)));
    if (!isOn) await unplace([key]);
  }

  /**
   * Deactivated, the browser skips every breakpoint but keeps them placed, so activating again needs no placing.
   * The choice is kept and applied again on every attach.
   */
  async function activateBreakpoints(isActive: boolean) {
    await call('Debugger.setBreakpointsActive', { active: isActive });
    setAreBreakpointsActive(isActive);
    writeStored(BREAKPOINTS_ACTIVE_KEY, String(isActive));
  }

  /**
   * The browser cannot change a placed breakpoint's condition, so it is removed and the placement effect puts it back.
   */
  async function setBreakpointRule(breakpoint: Breakpoint, rule: BreakpointRule, text: string) {
    const key = breakpointKey(breakpoint);

    updateBreakpoints((current) =>
      current.map((kept) => (breakpointKey(kept) === key ? withBreakpointRule(kept, rule, text) : kept)),
    );
    await unplace([key]);
  }

  async function removeAllBreakpoints() {
    const keys = breakpoints.map(breakpointKey);

    updateBreakpoints(() => []);
    await unplace(keys);
  }

  /**
   * The text is evaluated where the code is paused, so it may use the variables in scope there.
   */
  async function editValue(owner: VariableOwner, name: string, text: string) {
    if (frame === undefined) return;

    const evaluated = (await call('Debugger.evaluateOnCallFrame', {
      callFrameId: frame.callFrameId,
      expression: asExpression(text),
      silent: true,
    })) as Evaluated;

    if (evaluated.exceptionDetails !== undefined) throw new Error(exceptionMessage(evaluated.exceptionDetails));

    const newValue = callArgument(evaluated.result);

    if (owner.type === 'scope') {
      await call('Debugger.setVariableValue', {
        callFrameId: frame.callFrameId,
        scopeNumber: owner.scopeNumber,
        variableName: name,
        newValue,
      });
      return;
    }

    const assigned = (await call('Runtime.callFunctionOn', {
      objectId: owner.objectId,
      functionDeclaration: SET_PROPERTY,
      arguments: [{ value: name }, newValue],
      silent: true,
    })) as Evaluated;

    if (assigned.exceptionDetails !== undefined) throw new Error(exceptionMessage(assigned.exceptionDetails));
  }

  /**
   * Getters may run, but anything that changes the page throws instead, as the browser's own hover does.
   */
  async function evaluate(expression: string): Promise<Variable | undefined> {
    if (frame === undefined) return undefined;

    const { result, exceptionDetails } = (await call('Debugger.evaluateOnCallFrame', {
      callFrameId: frame.callFrameId,
      expression,
      silent: true,
      throwOnSideEffect: true,
    })) as Evaluated;
    if (exceptionDetails !== undefined) return undefined;

    return {
      name: expression,
      value: describeValue(result),
      objectId: isExpandable(result) ? result.objectId : undefined,
    };
  }

  /**
   * Paused, the code runs in the selected frame, where its variables are; otherwise in the page, as typed into the
   * browser's console.
   */
  async function runInPage(expression: string) {
    const options = { expression, includeCommandLineAPI: true, generatePreview: true };
    const evaluated = (await (frame === undefined
      ? call('Runtime.evaluate', { ...options, replMode: true, awaitPromise: true, userGesture: true })
      : call('Debugger.evaluateOnCallFrame', { ...options, callFrameId: frame.callFrameId }))) as Evaluated;

    if (evaluated.exceptionDetails === undefined) browserConsole.note('result', valueText(evaluated.result));
    else browserConsole.note('error', exceptionMessage(evaluated.exceptionDetails));
  }

  function step(kind: (typeof STEPS)[number]) {
    const top = frames?.[0];
    if (top === undefined) return;

    lastCommand.current = kind;
    stepStart.current =
      kind === 'stepOver' || kind === 'stepInto'
        ? { kind, sourceUrl: top.sourceUrl, line: top.line, depth: frames?.length ?? 0, repeats: 0 }
        : undefined;

    call(`Debugger.${kind}`).catch(showFailure);
  }

  return {
    status,
    tabs,
    tabId,
    sources,
    breakpoints,
    frames,
    frameIndex,
    frame,
    scopes,
    connect: (browser: Browser, profile: Profile) => void connect(browser, profile).catch(showFailure),
    disconnect: () => void disconnectBrowser().catch(showFailure),
    refreshTabs: () => void refreshTabs().catch(showFailure),
    attach: (targetId: string) => void attach(targetId).catch(showFailure),
    toggleBreakpoint: (sourceUrl: string, line: number) => void toggleBreakpoint(sourceUrl, line).catch(showFailure),
    selectFrame: setFrameIndex,
    editValue: async (owner: VariableOwner, name: string, text: string) => {
      await editValue(owner, name, text);
      setFrames((current) => current?.map((shown) => ({ ...shown })));
    },
    loadChildren: (objectId: string) => properties(session.current, objectId),
    lineEdits: lineEditing.lineEdits,
    editBlock: lineEditing.editBlock,
    editFile: lineEditing.editFile,
    markSaved: (sourceUrl: string) => void lineEditing.markSaved(sourceUrl).catch(showFailure),
    restoreFile: lineEditing.restoreFile,
    restoreEveryFile: lineEditing.restoreEveryFile,
    isReloadPending: lineEditing.isReloadPending,
    isEditingOn: lineEditing.isEditingOn,
    changeEditingOn: lineEditing.changeEditingOn,
    reloadPage: async () => {
      if (isReloading.current) return;
      isReloading.current = true;
      try {
        if (frames !== undefined) await call('Debugger.resume');
        await call('Page.reload');
      } finally {
        isReloading.current = false;
      }
    },
    tabOrigin: originOf(tabs.find((tab) => tab.targetId === tabId)?.url ?? ''),
    evaluate,
    pause: () => {
      lastCommand.current = 'pause';
      call('Debugger.pause').catch(showFailure);
    },
    pauseReason,
    switchBreakpoint: (breakpoint: Breakpoint, isOn: boolean) =>
      void switchBreakpoint(breakpoint, isOn).catch(showFailure),
    removeAllBreakpoints: () => void removeAllBreakpoints().catch(showFailure),
    setBreakpointRule: (breakpoint: Breakpoint, rule: BreakpointRule, text: string) =>
      void setBreakpointRule(breakpoint, rule, text).catch(showFailure),
    areBreakpointsActive,
    activateBreakpoints: (isActive: boolean) => void activateBreakpoints(isActive).catch(showFailure),
    step,
    network,
    mocks,
    logs: {
      ...browserConsole,
      sourceOf: logSource,
      canRun: status === 'connected' && tabId !== undefined,
      isPaused: frame !== undefined,
      run: (expression: string) => {
        browserConsole.note('command', expression);
        runInPage(expression).catch((error: unknown) => browserConsole.note('error', errorText(error)));
      },
    },
  };
}

function callOn(session: Session | undefined, method: string, params: object = {}): Promise<unknown> {
  if (session === undefined) return Promise.reject(new Error('not-connected'));

  return session.client.call(method, params, session.sessionId);
}

async function loadScopes(session: Session | undefined, shown: Frame): Promise<ScopeVariables[]> {
  const inspected = shown.callFrame.scopeChain
    .map((scope, scopeNumber) => ({ scope, scopeNumber }))
    .filter(({ scope }) => scope.type !== 'global');

  return Promise.all(
    inspected.map(async ({ scope, scopeNumber }) => ({
      id: scope.object.objectId ?? scope.type,
      type: scope.type,
      scopeNumber,
      variables: await properties(session, scope.object.objectId),
    })),
  );
}

async function properties(session: Session | undefined, objectId: string | undefined): Promise<Variable[]> {
  if (objectId === undefined) return [];

  const { result } = (await callOn(session, 'Runtime.getProperties', { objectId, ownProperties: true })) as {
    result: PropertyDescriptor[];
  };

  return result.map((property) => ({
    name: property.name,
    value: describeValue(property.value),
    objectId: isExpandable(property.value) ? property.value?.objectId : undefined,
  }));
}

/**
 * A breakpoint asked on a line without code lands on the next line that has some; it is kept where it landed.
 */
function movedBreakpoint(current: Breakpoint[], askedKey: string, placedAt: Breakpoint): Breakpoint[] {
  const others = current.filter(
    (breakpoint) => breakpointKey(breakpoint) !== askedKey && breakpointKey(breakpoint) !== breakpointKey(placedAt),
  );

  return [...others, placedAt];
}

export type DebuggerState = ReturnType<typeof useDebugger>;
