import { ChevronDown, ChevronUp, Columns2, CornerDownRight, Rows2 } from 'lucide-react';
import { useDeferredValue, useRef, useState } from 'react';
import type { VListHandle } from 'virtua';
import { ToolButton } from '@/components/ToolButton.tsx';
import { Textarea } from '@/components/ui/textarea.tsx';
import { Toggle } from '@/components/ui/toggle.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { DiffView } from './DiffView.tsx';
import {
  COMPARE_VIEWS,
  type CompareView,
  type DiffOptions,
  type DiffSummary,
  diffBlocks,
  diffSummary,
  splitLines,
  splitRows,
  unifiedRows,
} from './text-diff.ts';

const VIEW_ICONS = { split: Columns2, unified: Rows2 } as const;

const OPTION_KEYS = { isIgnoringSpaces: 'ignoreSpaces', isIgnoringCase: 'ignoreCase' } as const;

const SIDES = ['original', 'modified'] as const;

/**
 * The texts live as long as the window, like the JSON page's: nothing is saved.
 */
export default function ComparePage() {
  const { t } = useTranslation();
  const [texts, setTexts] = useState<Record<Side, string>>({ original: '', modified: '' });
  const [view, setView] = useState<CompareView>('split');
  const [options, setOptions] = useState<DiffOptions>({ isIgnoringSpaces: false, isIgnoringCase: false });
  const [changeIndex, setChangeIndex] = useState(0);
  const listRef = useRef<VListHandle>(null);

  const original = useDeferredValue(texts.original);
  const modified = useDeferredValue(texts.modified);
  const blocks = diffBlocks(original, modified, options);
  const { rows, changeStarts } = view === 'split' ? splitRows(blocks) : unifiedRows(blocks);
  const summary = diffSummary(blocks);

  function goToChange(step: number) {
    const next = (changeIndex + step + changeStarts.length) % changeStarts.length;
    setChangeIndex(next);
    listRef.current?.scrollToIndex(changeStarts[next] ?? 0, { align: 'start' });
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex min-w-0 items-center gap-2">
        <ViewPicker view={view} onChange={setView} />
        <OptionToggles options={options} onChange={setOptions} />
        <span className="ml-auto" />
        {(original !== '' || modified !== '') && <SummaryLine summary={summary} />}
        <ToolButton label={t('compare.previous')} isDisabled={summary.changes === 0} onClick={() => goToChange(-1)}>
          <ChevronUp aria-hidden />
        </ToolButton>
        <ToolButton label={t('compare.next')} isDisabled={summary.changes === 0} onClick={() => goToChange(1)}>
          <ChevronDown aria-hidden />
        </ToolButton>
      </div>
      <div className="grid h-48 shrink-0 gap-4 md:grid-cols-2">
        {SIDES.map((side) => (
          <TextPanel
            key={side}
            side={side}
            text={texts[side]}
            onChange={(text) => setTexts({ ...texts, [side]: text })}
          />
        ))}
      </div>
      <section
        aria-label={t('compare.result')}
        className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card"
      >
        {resultBody()}
      </section>
    </div>
  );

  function resultBody() {
    if (original === '' && modified === '') {
      return <EmptyResult title={t('compare.empty.title')} hint={t('compare.empty.hint')} />;
    }
    if (summary.changes === 0) return <EmptyResult title={t('compare.same')} hint={undefined} />;
    return <DiffView rows={rows} view={view} listRef={listRef} />;
  }
}

function ViewPicker({ view, onChange }: { view: CompareView; onChange: (view: CompareView) => void }) {
  const { t } = useTranslation();

  function change(value: string) {
    const picked = COMPARE_VIEWS.find((option) => option === value);
    if (picked !== undefined) onChange(picked);
  }

  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      value={view}
      onValueChange={change}
      aria-label={t('compare.views.label')}
      className="shrink-0"
    >
      {COMPARE_VIEWS.map((option) => {
        const Icon = VIEW_ICONS[option];

        return (
          <ToggleGroupItem key={option} value={option} className="px-3 data-[state=on]:bg-selected">
            <Icon aria-hidden />
            {t(`compare.views.${option}`)}
          </ToggleGroupItem>
        );
      })}
    </ToggleGroup>
  );
}

function OptionToggles({ options, onChange }: { options: DiffOptions; onChange: (options: DiffOptions) => void }) {
  const { t } = useTranslation();
  const optionNames = Object.keys(OPTION_KEYS).filter((name): name is keyof DiffOptions => name in OPTION_KEYS);

  return (
    <fieldset aria-label={t('compare.options.label')} className="flex shrink-0 gap-2">
      {optionNames.map((name) => (
        <Toggle
          key={name}
          variant="outline"
          pressed={options[name]}
          onPressedChange={(isPressed) => onChange({ ...options, [name]: isPressed })}
          className="px-3 data-[state=on]:bg-primary/20 data-[state=on]:text-primary-ink"
        >
          {t(`compare.options.${OPTION_KEYS[name]}`)}
        </Toggle>
      ))}
    </fieldset>
  );
}

function SummaryLine({ summary }: { summary: DiffSummary }) {
  const { t } = useTranslation();

  return (
    <p className="flex shrink-0 items-center gap-2.5 text-xs">
      <span className="font-mono text-added">{t('compare.added', { count: summary.added })}</span>
      <span className="font-mono text-removed">{t('compare.removed', { count: summary.removed })}</span>
      <span className="text-muted-foreground">{t('compare.changes', { count: summary.changes })}</span>
    </p>
  );
}

function TextPanel({ side, text, onChange }: { side: Side; text: string; onChange: (text: string) => void }) {
  const { t } = useTranslation();
  const label = t(`compare.sides.${side}`);

  return (
    <div className="flex min-h-0 flex-col gap-1.5">
      <span className="flex h-5 shrink-0 items-center text-muted-foreground text-xs">
        <span className="truncate">{label}</span>
        <span className="ml-auto">{t('compare.lines', { count: splitLines(text).length })}</span>
      </span>
      <Textarea
        value={text}
        onChange={(event) => onChange(event.target.value)}
        aria-label={label}
        placeholder={t(`compare.placeholders.${side}`)}
        spellCheck={false}
        wrap="off"
        className="field-sizing-fixed min-h-0 flex-1 resize-none bg-card p-3 font-mono md:text-xs dark:bg-card"
      />
    </div>
  );
}

function EmptyResult({ title, hint }: { title: string; hint: string | undefined }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-1 px-6 text-center text-muted-foreground text-sm">
      <span className="mb-2 grid size-11 place-items-center rounded-xl bg-muted">
        <CornerDownRight aria-hidden className="size-5" />
      </span>
      <span className="font-medium text-foreground">{title}</span>
      {hint !== undefined && <span className="max-w-80">{hint}</span>}
    </div>
  );
}

type Side = (typeof SIDES)[number];
