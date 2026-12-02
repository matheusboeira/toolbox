import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { type Browser, connectBrowser, disconnectBrowser, sendToBrowser } from '@/api/debugger.ts';
import { useStoredList } from '@/components/useStoredList.ts';
import { errorText, t } from '@/i18n/translate.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { type CdpClient, type CdpEvent, createCdpClient } from './cdp.ts';
import {
  asExpression,
  callArgument,
  type ExceptionDetails,
  exceptionMessage,
  SET_PROPERTY,
  type VariableOwner,
} from './edit-value.ts';
import { type GeneratedSpan, generatedSpan, isVerbatim, type LineEdit, replaceSpan, spanText } from './line-edit.ts';
import { localTab, originOf } from './local-tab.ts';
import type { CallFrame, EvaluateResult, Paused, PropertyDescriptor, ScriptParsed, TargetInfo } from './protocol.ts';
import {
  type Breakpoint,
  breakpointKey,
  breakpointTarget,
  describeValue,
  isBreakpoint,
  isExpandable,
  type LoadedScript,
  mappingsOf,
  type RemoteValue,
  type Source,
  sourceLine,
  sourceLines,
} from './scripts.ts';
import { inlineSourceMap, parseSourceMap, resolveSource } from './source-map.ts';
import { type StepStart, shouldStepAgain } from './stepping.ts';

const SOURCES_FLUSH_MILLISECONDS = 150;

const LIBRARY_PATTERNS = ['/node_modules/'];

const LAST_ORIGIN_KEY = 'toolbox.debugger.lastOrigin';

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

type ScriptEdit = { status?: string; exceptionDetails?: ExceptionDetails };

export function useDebugger() {
  const [status, setStatus] = useState<Status>('disconnected');
  const [tabs, setTabs] = useState<Tab[]>([]);
  const [tabId, setTabId] = useState<string>();
  const [sources, setSources] = useState<ReadonlyMap<string, Source>>(new Map());
  const { list: breakpoints, update: updateBreakpoints } = useStoredList('toolbox.debugger.breakpoints', isBreakpoint);
  const [placedIds, setPlacedIds] = useState<ReadonlyMap<string, string>>(new Map());
  const [frames, setFrames] = useState<Frame[]>();
  const [frameIndex, setFrameIndex] = useState(0);
  const [scopes, setScopes] = useState<ScopeVariables[]>([]);
  const [lineEdits, setLineEdits] = useState<ReadonlyMap<string, LineEdit>>(new Map());
  const session = useRef<Session>(undefined);
  const scripts = useRef(new Map<string, LoadedScript>());
  const pendingSources = useRef(new Map<string, Source>());
  const flushTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const placing = useRef(new Set<string>());
  const stepStart = useRef<StepStart>(undefined);
  const generatedTexts = useRef(new Map<string, string>());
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

      placing.current.add(key);
      callOn(session.current, 'Debugger.setBreakpointByUrl', target)
        .then((placed) => {
          const placedAt = { sourceUrl: breakpoint.sourceUrl, line: target.line };
          const { breakpointId } = placed as { breakpointId: string };

          setPlacedIds((current) => new Map([...current, [breakpointKey(placedAt), breakpointId]]));
          updateBreakpoints((current) => movedBreakpoint(current, key, placedAt));
        })
        .catch(showFailure)
        .finally(() => placing.current.delete(key));
    }
  }, [breakpoints, sources, placedIds, updateBreakpoints]);

  const call = (method: string, params: object = {}): Promise<unknown> => callOn(session.current, method, params);

  async function connect(browser: Browser) {
    const client = createCdpClient(sendToBrowser, handleEvent);

    setStatus('connecting');
    try {
      await connectBrowser(browser, (event) =>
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
    generatedTexts.current = new Map();
    setLineEdits(new Map());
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
    const attached = (await current.client.call('Target.attachToTarget', { targetId, flatten: true })) as {
      sessionId: string;
    };

    session.current = { ...current, sessionId: attached.sessionId };
    const { targetInfo } = (await current.client.call('Target.getTargetInfo', { targetId })) as {
      targetInfo: TargetInfo;
    };
    writeStored(LAST_ORIGIN_KEY, originOf(targetInfo.url) ?? '');
    await call('Debugger.enable');
    await call('Debugger.setBlackboxPatterns', { patterns: LIBRARY_PATTERNS });
  }

  function handleEvent(event: CdpEvent) {
    if (event.sessionId === undefined || event.sessionId !== session.current?.sessionId) return;

    const handlers: Readonly<Record<string, (params: never) => void>> = {
      'Debugger.scriptParsed': (params: ScriptParsed) => void loadScript(params).catch(showFailure),
      'Debugger.paused': paused,
      'Debugger.resumed': () => setFrames(undefined),
    };

    handlers[event.method]?.(event.params as never);
  }

  async function loadScript({ scriptId, url, sourceMapURL }: ScriptParsed) {
    const script: LoadedScript = { scriptId, url, sources: [], encodedMappings: undefined };

    scripts.current.set(scriptId, script);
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
    const expression = `fetch(${JSON.stringify(url)}).then((response) => (response.ok ? response.text() : ''))`;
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
      setSources((current) => new Map([...current, ...batch]));
    }, SOURCES_FLUSH_MILLISECONDS);
  }

  function paused({ callFrames, hitBreakpoints = [] }: Paused) {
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
    setFrames(mapped);
    setFrameIndex(0);
    void ensureGeneratedSource(callFrames[0]).catch(showFailure);
    void getCurrentWindow().setFocus().catch(showFailure);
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
    const placedId = placedIds.get(key);

    if (!breakpoints.some((breakpoint) => breakpointKey(breakpoint) === key)) {
      updateBreakpoints((current) => [...current, { sourceUrl, line }]);
      return;
    }

    updateBreakpoints((current) => current.filter((breakpoint) => breakpointKey(breakpoint) !== key));
    if (placedId === undefined) return;

    setPlacedIds((current) => new Map([...current].filter(([placedKey]) => placedKey !== key)));
    await call('Debugger.removeBreakpoint', { breakpointId: placedId });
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

  async function generatedText(scriptId: string): Promise<string> {
    const known = generatedTexts.current.get(scriptId);
    if (known !== undefined) return known;

    const { scriptSource } = (await call('Debugger.getScriptSource', { scriptId })) as { scriptSource: string };
    generatedTexts.current.set(scriptId, scriptSource);
    return scriptSource;
  }

  async function replaceScript(scriptId: string, scriptSource: string) {
    const edited = (await call('Debugger.setScriptSource', {
      scriptId,
      scriptSource,
      allowTopFrameEditing: true,
    })) as ScriptEdit;

    if (edited.exceptionDetails !== undefined) throw new Error(exceptionMessage(edited.exceptionDetails));
    if (edited.status !== undefined && edited.status !== 'Ok') throw new Error(edited.status);
    generatedTexts.current.set(scriptId, scriptSource);
  }

  /**
   * shortcut: other code on the same generated line keeps its old columns, so its breakpoints may land off;
   * shift the mappings after an edit if that turns up.
   */
  async function editLine(sourceUrl: string, line: number, text: string) {
    const source = sources.get(sourceUrl);
    const script = source && scripts.current.get(source.scriptId);
    if (source === undefined || script === undefined) return;

    const generated = await generatedText(script.scriptId);
    const previous = lineEdits.get(breakpointKey({ sourceUrl, line }));
    const span = previous?.span ?? editableSpan(script, source, line, generated);
    if (span === undefined) throw new Error(t('debugger.lineEdit.notVerbatim'));

    const replaced = replaceSpan(generated, span, text);
    await replaceScript(script.scriptId, replaced.generated);

    const originalText = previous?.originalText ?? source.lines[line] ?? '';
    setLineEdits((current) =>
      withLineEdit(current, sourceUrl, line, { scriptId: script.scriptId, span: replaced.span, originalText }, text),
    );
    setSources((current) => withLine(current, sourceUrl, line, text));
  }

  function step(kind: (typeof STEPS)[number]) {
    const top = frames?.[0];
    if (top === undefined) return;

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
    connect: (browser: Browser) => void connect(browser).catch(showFailure),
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
    lineEdits,
    editLine,
    evaluate,
    pause: () => void call('Debugger.pause').catch(showFailure),
    step,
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

function editableSpan(
  script: LoadedScript,
  source: Source,
  line: number,
  generated: string,
): GeneratedSpan | undefined {
  const generatedLines = generated.split('\n');
  const span =
    source.sourceIndex === undefined
      ? { line, start: 0, end: (generatedLines[line] ?? '').replace(/\r$/, '').length }
      : generatedSpan(mappingsOf(script), source.sourceIndex, line, generatedLines);

  return span !== undefined && isVerbatim(source.lines[line] ?? '', spanText(generated, span)) ? span : undefined;
}

/**
 * Typing the original text back removes the edit, since the code is as it was.
 */
function withLineEdit(
  current: ReadonlyMap<string, LineEdit>,
  sourceUrl: string,
  line: number,
  lineEdit: LineEdit,
  text: string,
): ReadonlyMap<string, LineEdit> {
  const key = breakpointKey({ sourceUrl, line });
  const next = new Map(current);

  if (text === lineEdit.originalText) next.delete(key);
  else next.set(key, lineEdit);
  return next;
}

function withLine(
  current: ReadonlyMap<string, Source>,
  sourceUrl: string,
  line: number,
  text: string,
): ReadonlyMap<string, Source> {
  const source = current.get(sourceUrl);
  if (source === undefined) return current;

  const lines = source.lines.with(line, text);
  return new Map(current).set(sourceUrl, { ...source, lines });
}

function showFailure(error: unknown) {
  toast.error(t('debugger.commandFailed'), { description: error instanceof Error ? error.message : errorText(error) });
}

export type DebuggerState = ReturnType<typeof useDebugger>;
