import { type Dispatch, type RefObject, type SetStateAction, useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import {
  readStoredEdits,
  readStoredPart,
  removeStoredPart,
  writeStoredEdits,
  writeStoredPart,
} from '@/api/debugger.ts';
import { errorText, t } from '@/i18n/translate.ts';
import { readStored, writeStored } from '@/lib/browser-storage.ts';
import { fileHunks } from './file-hunks.ts';
import {
  editedRows,
  editKey,
  type GeneratedRegion,
  generatedRegions,
  isSettled,
  isVerbatim,
  type LineEdit,
  type LineRange,
  overlaps,
  rangeLabel,
  regionText,
  savedLinesOf,
  wholeLines,
  withEditedLines,
  withoutOverlapping,
} from './line-edit.ts';
import { externalMapUrl } from './script-overrides.ts';
import { type LoadedScript, mappingsOf, pathOf, type Source } from './scripts.ts';
import { mapWithMappings, servedScript } from './served-script.ts';
import {
  type BuiltScript,
  builtScriptOf,
  PART_KINDS,
  parsedStoredEdits,
  partFile,
  partName,
  partTexts,
  type StoredEdits,
  storedBuiltScript,
  storedEdits,
} from './stored-edits.ts';
import type { SetFetchPatterns } from './useFetchPatterns.ts';
import { useScriptOverrides } from './useScriptOverrides.ts';

const EDITING_KEY = 'toolbox.debugger.isEditingOn';

export type LineEditsContext = {
  call: (method: string, params?: object) => Promise<unknown>;
  fetchInPage: (url: string) => Promise<string>;
  scripts: RefObject<Map<string, LoadedScript>>;
  setSources: Dispatch<SetStateAction<ReadonlyMap<string, Source>>>;
  setFetchPatterns: SetFetchPatterns;
};

const servedUrls = (scriptUrl: string, { mapUrl }: BuiltScript): string[] =>
  mapUrl === undefined ? [scriptUrl] : [scriptUrl, mapUrl];

const toMap = (edits: readonly LineEdit[]) => new Map(edits.map((edit) => [editKey(edit), edit]));

export function useLineEdits(sources: ReadonlyMap<string, Source>, context: LineEditsContext) {
  const [lineEdits, setLineEdits] = useState<ReadonlyMap<string, LineEdit>>(new Map());
  const [isReloadPending, setIsReloadPending] = useState(false);
  const [isEditingOn, setIsEditingOn] = useState(readStored(EDITING_KEY) !== 'false');
  const lineEditsRef = useRef(lineEdits);
  const origin = useRef<string>(undefined);
  const overrides = useScriptOverrides(context.call, context.setFetchPatterns, dropStale);
  const builtScripts = useRef(new Map<string, BuiltScript>());
  const builtLines = useRef(new Map<string, readonly string[]>());
  const mapUrls = useRef(new Map<string, string>());
  const writtenParts = useRef(new Map<string, BuiltScript>());
  const storing = useRef(Promise.resolve());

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
    const parts = { text: scriptSource, encodedMappings: script.encodedMappings ?? '', mapText };
    const built = builtScriptOf(parts, mapUrl, mappingsOf(script));

    builtScripts.current.set(script.url, built);
    return built;
  }

  function builtSourceLines(source: Source): readonly string[] {
    const known = builtLines.current.get(source.url) ?? source.lines;

    builtLines.current.set(source.url, known);
    return known;
  }

  function regionsOf(source: Source, built: BuiltScript, ranges: readonly LineRange[]) {
    const regions =
      source.sourceIndex === undefined
        ? ranges.map((range) => wholeLines(built.lines, range))
        : generatedRegions(built.mappings, source.sourceIndex, ranges, built.lines);
    const sourceLines = builtSourceLines(source);

    return regions.map((region, index): GeneratedRegion | undefined => {
      const range = ranges[index];
      if (region === undefined || range === undefined) return undefined;

      const compiled = sourceLines.slice(range.first, range.last + 1).join('\n');
      return isVerbatim(compiled, regionText(built.lines, region)) ? region : undefined;
    });
  }

  async function serve(scriptUrl: string, edits: readonly LineEdit[]) {
    const built = builtScripts.current.get(scriptUrl);
    const own = edits.filter((edit) => edit.scriptUrl === scriptUrl);
    if (built === undefined) return;

    if (own.length === 0) {
      await overrides.remove(servedUrls(scriptUrl, built));
      return;
    }
    const served = servedScript(built.lines, built.mappings, own);
    await overrides.set(scriptUrl, { original: built.text, served: served.text });
    if (built.mapUrl !== undefined && built.mapText !== undefined) {
      await overrides.set(built.mapUrl, {
        original: built.mapText,
        served: mapWithMappings(built.mapText, served.mappings),
      });
    }
  }

  /**
   * Only a built script not written yet: the same one is never written twice.
   */
  async function writeNewParts(builts: ReadonlyMap<string, BuiltScript>) {
    for (const [part, built] of builts) {
      if (writtenParts.current.get(part) === built) continue;

      for (const [name, text] of partTexts(part, built)) await writeStoredPart(name, text);
      writtenParts.current.set(part, built);
    }
  }

  async function removeUnusedParts(kept: ReadonlyMap<string, BuiltScript>) {
    for (const part of [...writtenParts.current.keys()].filter((written) => !kept.has(written))) {
      writtenParts.current.delete(part);
      for (const kind of PART_KINDS) await removeStoredPart(partFile(part, kind));
    }
  }

  /**
   * The parts first, so the stored edits never name a part not written yet.
   */
  async function writeKeptEdits(pageOrigin: string, stored: StoredEdits | undefined, builts: Map<string, BuiltScript>) {
    await writeNewParts(builts);
    await writeStoredEdits(pageOrigin, stored === undefined ? null : JSON.stringify(stored));
    await removeUnusedParts(builts);
  }

  /**
   * Kept per page origin, so the next session serves them again; one write at a time, so a slow first write of a
   * large script never races the next edit's.
   */
  function keep(edits: Iterable<LineEdit>) {
    const pageOrigin = origin.current;
    if (pageOrigin === undefined) return;

    const stored = storedEdits(edits, builtScripts.current, builtLines.current, (url) => partName(pageOrigin, url));
    const builts = new Map(
      (stored?.scripts ?? []).flatMap((script) => {
        const built = builtScripts.current.get(script.url);
        return built === undefined ? [] : [[script.part, built] as const];
      }),
    );
    storing.current = storing.current
      .then(() => writeKeptEdits(pageOrigin, stored, builts))
      .catch((error: unknown) => {
        toast.error(t('debugger.storedEdits.keepFailed'), { description: errorText(error) });
      });
  }

  function apply(next: readonly LineEdit[], shown: readonly LineEdit[]) {
    setLineEdits(toMap(next));
    setIsReloadPending(true);
    context.setSources((current) => withEditedLines(current, shown));
    keep(next);
  }

  /**
   * The server sent something other than the file the edits were made on, so they no longer fit it.
   */
  function dropStale(url: string) {
    const [scriptUrl, built] =
      [...builtScripts.current].find(([script, { mapUrl }]) => url === script || url === mapUrl) ?? [];
    if (scriptUrl === undefined || built === undefined) return;

    const all = [...lineEditsRef.current.values()];
    const next = all.filter((edit) => edit.scriptUrl !== scriptUrl);
    for (const edit of all.filter((own) => own.scriptUrl === scriptUrl)) builtLines.current.delete(edit.sourceUrl);
    builtScripts.current.delete(scriptUrl);
    lineEditsRef.current = toMap(next);
    setLineEdits(lineEditsRef.current);
    keep(next);
    toast.warning(t('debugger.storedEdits.stale', { file: pathOf(scriptUrl) }));
    overrides
      .remove(servedUrls(scriptUrl, built))
      .catch((error: unknown) => toast.error(t('debugger.storedEdits.keepFailed'), { description: errorText(error) }));
  }

  async function keptEdits(pageOrigin: string | undefined, isOn: boolean) {
    const text = pageOrigin === undefined || !isOn ? null : await readStoredEdits(pageOrigin);
    return text === null ? undefined : parsedStoredEdits(text);
  }

  /**
   * The page running now loaded before the edits were served, so they run from its next load.
   */
  async function restore(pageOrigin: string | undefined, isOn: boolean) {
    origin.current = pageOrigin;
    const stored = await keptEdits(pageOrigin, isOn);
    if (stored === undefined) return;

    for (const script of stored.scripts) {
      const built = await storedBuiltScript(script, readStoredPart);
      builtScripts.current.set(script.url, built);
      writtenParts.current.set(script.part, built);
    }
    for (const [url, lines] of stored.sourceLines) builtLines.current.set(url, lines);
    lineEditsRef.current = toMap(stored.edits);
    setLineEdits(lineEditsRef.current);
    for (const script of stored.scripts) await serve(script.url, stored.edits);
    setIsReloadPending(true);
    context.setSources((current) => withEditedLines(current, stored.edits));
  }

  /**
   * Off, the page runs its own files and nothing can be edited; the kept edits wait for the switch to come back on.
   */
  async function changeEditingOn(isOn: boolean) {
    const all = [...lineEditsRef.current.values()];
    const urls = [...builtScripts.current].flatMap(([url, built]) => servedUrls(url, built));

    writeStored(EDITING_KEY, String(isOn));
    setIsEditingOn(isOn);
    setIsReloadPending(true);
    if (isOn) {
      await restore(origin.current, true);
      return;
    }
    builtScripts.current = new Map();
    builtLines.current = new Map();
    lineEditsRef.current = new Map();
    setLineEdits(lineEditsRef.current);
    context.setSources((current) =>
      withEditedLines(
        current,
        all.map((edit) => ({ ...edit, text: edit.compiledLines.join('\n') })),
      ),
    );
    await overrides.remove(urls);
  }

  /**
   * shortcut: nothing checks the edited script parses until a load runs it; compile it first if broken edits turn
   * out common.
   */
  async function editBlock(sourceUrl: string, range: LineRange, text: string) {
    const source = sources.get(sourceUrl);
    const script = source && context.scripts.current.get(source.scriptId);
    if (source === undefined || script === undefined) return;

    const built = await builtScript(script);
    const [region] = regionsOf(source, built, [range]);
    if (region === undefined) throw new Error(t('debugger.lineEdit.notVerbatim'));

    const compiledLines = builtSourceLines(source).slice(range.first, range.last + 1);
    const savedLines = savedLinesOf(lineEdits.values(), sourceUrl, range, compiledLines);
    const edit = { sourceUrl, scriptUrl: script.url, firstLine: range.first, compiledLines, savedLines, text, region };
    const others = withoutOverlapping(lineEdits.values(), sourceUrl, range);
    const next = isSettled(edit) ? others : [...others, edit];

    await serve(script.url, next);
    apply(next, [edit]);
  }

  /**
   * Each stretch the typed file changes becomes a block edit, all or none: a stretch the compiler rewrote refuses
   * the whole file. Earlier edits no stretch touches were typed back as built.
   */
  async function editFile(sourceUrl: string, text: string) {
    const source = sources.get(sourceUrl);
    const script = source && context.scripts.current.get(source.scriptId);
    if (source === undefined || script === undefined) return;

    const built = await builtScript(script);
    const compiled = builtSourceLines(source);
    const all = [...lineEdits.values()];
    const earlier = all.filter((edit) => edit.sourceUrl === sourceUrl);
    const hunks = fileHunks(compiled, text.split('\n'), earlier);
    const regions = regionsOf(
      source,
      built,
      hunks.map((hunk) => hunk.range),
    );
    const refused = hunks.filter((_, index) => regions[index] === undefined).map((hunk) => rangeLabel(hunk.range));
    if (refused.length > 0) throw new Error(t('debugger.lineEdit.refused', { lines: refused.join(', ') }));

    const edits = hunks.flatMap(({ range, text: hunkText }, index) => {
      const compiledLines = compiled.slice(range.first, range.last + 1);
      const savedLines = savedLinesOf(earlier, sourceUrl, range, compiledLines);
      const region = regions[index];
      return region === undefined
        ? []
        : [
            {
              sourceUrl,
              scriptUrl: script.url,
              firstLine: range.first,
              compiledLines,
              savedLines,
              text: hunkText,
              region,
            },
          ];
    });
    const typedBack = earlier
      .filter((edit) => !hunks.some((hunk) => overlaps(edit, hunk.range)))
      .map((edit) => ({ ...edit, text: edit.compiledLines.join('\n') }));
    const shown = [...edits, ...typedBack];
    const next = [...all.filter((edit) => edit.sourceUrl !== sourceUrl), ...shown.filter((edit) => !isSettled(edit))];

    await serve(script.url, next);
    apply(next, shown);
  }

  /**
   * Every file at once, since each restore starts from the edits of this render.
   */
  async function restoreFiles(sourceUrls: ReadonlySet<string>) {
    const all = [...lineEdits.values()];
    const restored = all
      .filter((edit) => sourceUrls.has(edit.sourceUrl))
      .map((edit) => ({ ...edit, text: edit.compiledLines.join('\n') }));
    const next = [
      ...all.filter((edit) => !sourceUrls.has(edit.sourceUrl)),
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
    const next = [...lineEdits.values()].map((edit) =>
      edit.sourceUrl === sourceUrl ? { ...edit, savedLines: editedRows(edit) } : edit,
    );
    setLineEdits(toMap(next));
    keep(next);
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
    origin.current = undefined;
    setIsReloadPending(false);
    overrides.clear();
    builtScripts.current = new Map();
    builtLines.current = new Map();
    mapUrls.current = new Map();
    writtenParts.current = new Map();
    setLineEdits(new Map());
  }

  return {
    lineEdits,
    editBlock,
    editFile,
    restoreFile: (sourceUrl: string) => restoreFiles(new Set([sourceUrl])),
    restoreEveryFile: () => restoreFiles(new Set([...lineEdits.values()].map((edit) => edit.sourceUrl))),
    markSaved,
    noteScript,
    sourcesLoaded,
    reset,
    isReloadPending,
    isEditingOn,
    changeEditingOn,
    restore: (pageOrigin: string | undefined) => restore(pageOrigin, isEditingOn),
    pageLoaded: () => setIsReloadPending(false),
    serveRequest: overrides.serve,
  };
}
