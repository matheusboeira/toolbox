import { type Dispatch, type RefObject, type SetStateAction, useEffect, useRef, useState } from 'react';
import { t } from '@/i18n/translate.ts';
import {
  editedRows,
  editKey,
  type GeneratedRegion,
  generatedRegion,
  isSettled,
  isVerbatim,
  type LineEdit,
  type LineRange,
  regionText,
  savedLinesOf,
  wholeLines,
  withEditedLines,
  withoutOverlapping,
} from './line-edit.ts';
import { externalMapUrl } from './script-overrides.ts';
import { type LoadedScript, mappingsOf, type Source } from './scripts.ts';
import { type LineInsertion, mapWithInsertedLines, servedScript } from './served-script.ts';
import type { Mapping } from './source-map.ts';
import { useScriptOverrides } from './useScriptOverrides.ts';

/**
 * A script as the server built it, kept from before the first edit: later loads get the edited one.
 */
type BuiltScript = {
  text: string;
  mappings: readonly Mapping[];
  mapUrl: string | undefined;
  mapText: string | undefined;
};

export type LineEditsContext = {
  call: (method: string, params?: object) => Promise<unknown>;
  fetchInPage: (url: string) => Promise<string>;
  scripts: RefObject<Map<string, LoadedScript>>;
  setSources: Dispatch<SetStateAction<ReadonlyMap<string, Source>>>;
};

const toMap = (edits: readonly LineEdit[]) => new Map(edits.map((edit) => [editKey(edit), edit]));

export function useLineEdits(sources: ReadonlyMap<string, Source>, context: LineEditsContext) {
  const [lineEdits, setLineEdits] = useState<ReadonlyMap<string, LineEdit>>(new Map());
  const [isReloadPending, setIsReloadPending] = useState(false);
  const lineEditsRef = useRef(lineEdits);
  const overrides = useScriptOverrides(context.call);
  const builtScripts = useRef(new Map<string, BuiltScript>());
  const builtLines = useRef(new Map<string, readonly string[]>());
  const mapUrls = useRef(new Map<string, string>());

  useEffect(() => {
    lineEditsRef.current = lineEdits;
  }, [lineEdits]);

  async function builtScript(script: LoadedScript): Promise<BuiltScript> {
    const known = builtScripts.current.get(script.url);
    if (known !== undefined) return known;

    const { scriptSource } = (await context.call('Debugger.getScriptSource', { scriptId: script.scriptId })) as {
      scriptSource: string;
    };
    const mapUrl = mapUrls.current.get(script.url);
    const mapText = mapUrl === undefined ? undefined : await context.fetchInPage(mapUrl);
    const built = { text: scriptSource, mappings: mappingsOf(script), mapUrl, mapText };

    builtScripts.current.set(script.url, built);
    return built;
  }

  function builtSourceLines(source: Source): readonly string[] {
    const known = builtLines.current.get(source.url) ?? source.lines;

    builtLines.current.set(source.url, known);
    return known;
  }

  function regionOf(source: Source, built: BuiltScript, range: LineRange): GeneratedRegion | undefined {
    const lines = built.text.split('\n');
    const region =
      source.sourceIndex === undefined
        ? wholeLines(lines, range)
        : generatedRegion(built.mappings, source.sourceIndex, range, lines);
    const compiled = builtSourceLines(source)
      .slice(range.first, range.last + 1)
      .join('\n');

    return region !== undefined && isVerbatim(compiled, regionText(built.text, region)) ? region : undefined;
  }

  async function serve(scriptUrl: string, edits: readonly LineEdit[]) {
    const built = builtScripts.current.get(scriptUrl);
    const own = edits.filter((edit) => edit.scriptUrl === scriptUrl);
    if (built === undefined) return;

    if (own.length === 0) {
      await overrides.remove(built.mapUrl === undefined ? [scriptUrl] : [scriptUrl, built.mapUrl]);
      return;
    }
    const served = servedScript(built.text, own);
    await overrides.set(scriptUrl, served.text);
    await serveMap(built, served.insertions);
  }

  /**
   * An external map moves along only when an edit added lines; otherwise the one built still fits.
   */
  async function serveMap(built: BuiltScript, insertions: readonly LineInsertion[]) {
    if (built.mapUrl === undefined || built.mapText === undefined) return;

    if (insertions.length === 0) await overrides.remove([built.mapUrl]);
    else await overrides.set(built.mapUrl, mapWithInsertedLines(built.mapText, insertions));
  }

  function apply(next: readonly LineEdit[], shown: readonly LineEdit[]) {
    setLineEdits(toMap(next));
    setIsReloadPending(true);
    context.setSources((current) => withEditedLines(current, shown));
  }

  /**
   * shortcut: other code on the edit's last generated line keeps its old columns, so its breakpoints may land off;
   * shift the mappings if that turns up. Nothing checks the edited script parses until a load runs it; compile it
   * first if broken edits turn out common.
   */
  async function editBlock(sourceUrl: string, range: LineRange, text: string) {
    const source = sources.get(sourceUrl);
    const script = source && context.scripts.current.get(source.scriptId);
    if (source === undefined || script === undefined) return;

    const built = await builtScript(script);
    const region = regionOf(source, built, range);
    if (region === undefined) throw new Error(t('debugger.lineEdit.notVerbatim'));

    const compiledLines = builtSourceLines(source).slice(range.first, range.last + 1);
    const savedLines = savedLinesOf(lineEdits.values(), sourceUrl, range, compiledLines);
    const edit = { sourceUrl, scriptUrl: script.url, firstLine: range.first, compiledLines, savedLines, text, region };
    const others = withoutOverlapping(lineEdits.values(), sourceUrl, range);
    const next = isSettled(edit) ? others : [...others, edit];

    await serve(script.url, next);
    apply(next, [edit]);
  }

  async function restoreFile(sourceUrl: string) {
    const all = [...lineEdits.values()];
    const restored = all
      .filter((edit) => edit.sourceUrl === sourceUrl)
      .map((edit) => ({ ...edit, text: edit.compiledLines.join('\n') }));
    const next = [
      ...all.filter((edit) => edit.sourceUrl !== sourceUrl),
      ...restored.filter((edit) => !isSettled(edit)),
    ];

    for (const scriptUrl of new Set(restored.map((edit) => edit.scriptUrl))) await serve(scriptUrl, next);
    apply(next, restored);
  }

  /**
   * The disk now has the edits, so the dev server serves them itself, along with any other change made since.
   */
  async function markSaved(sourceUrl: string) {
    const saved = [...lineEdits.values()].filter((edit) => edit.sourceUrl === sourceUrl);
    const scriptUrls = [...new Set(saved.map((edit) => edit.scriptUrl))];
    const mapUrls = scriptUrls.flatMap((url) => builtScripts.current.get(url)?.mapUrl ?? []);

    for (const url of scriptUrls) builtScripts.current.delete(url);
    builtLines.current.delete(sourceUrl);
    setLineEdits((current) =>
      toMap(
        [...current.values()].map((edit) =>
          edit.sourceUrl === sourceUrl ? { ...edit, savedLines: editedRows(edit) } : edit,
        ),
      ),
    );
    await overrides.remove([...scriptUrls, ...mapUrls]);
  }

  /**
   * A script loaded without an edit was built anew; one served edited keeps its edits over the reloaded sources.
   */
  function noteScript(scriptUrl: string, sourceMapUrl: string | undefined) {
    if (!overrides.has(scriptUrl)) builtScripts.current.delete(scriptUrl);
    const mapUrl = externalMapUrl(scriptUrl, sourceMapUrl);
    if (mapUrl !== undefined) mapUrls.current.set(scriptUrl, mapUrl);
  }

  function sourcesLoaded(batch: ReadonlyMap<string, Source>) {
    const isKept = (edit: LineEdit) => !batch.has(edit.sourceUrl) || overrides.has(edit.scriptUrl);
    const served = [...lineEditsRef.current.values()].filter((edit) => batch.has(edit.sourceUrl) && isKept(edit));

    for (const url of batch.keys()) {
      if (!served.some((edit) => edit.sourceUrl === url)) builtLines.current.delete(url);
    }
    context.setSources((current) => withEditedLines(new Map([...current, ...batch]), served));
    setLineEdits((current) => new Map([...current].filter(([, edit]) => isKept(edit))));
  }

  function reset() {
    setIsReloadPending(false);
    overrides.clear();
    builtScripts.current = new Map();
    builtLines.current = new Map();
    mapUrls.current = new Map();
    setLineEdits(new Map());
  }

  return {
    lineEdits,
    editBlock,
    restoreFile,
    markSaved,
    noteScript,
    sourcesLoaded,
    reset,
    isReloadPending,
    pageLoaded: () => setIsReloadPending(false),
    serveRequest: overrides.serve,
  };
}
