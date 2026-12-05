import { ArrowDownToLine, ArrowUpFromLine, ChevronRight, CornerDownRight, Trash2 } from 'lucide-react';
import { Fragment, type ReactNode, useEffect, useState } from 'react';
import { toast } from 'sonner';
import { ToolButton } from '@/components/ToolButton.tsx';
import { Textarea } from '@/components/ui/textarea.tsx';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { DECODINGS, type Decoding, decodeAll, encodeAll, type FoundDecoding, utf8Length } from './codecs.ts';
import { DecodedCard, ResultCard, ResultText } from './ResultCard.tsx';

const DIRECTIONS = ['decode', 'encode'] as const;

const DIRECTION_ICONS = { decode: ArrowDownToLine, encode: ArrowUpFromLine } as const;

const PANEL_HEADER = 'flex h-7 shrink-0 items-center gap-2 text-muted-foreground text-xs';

const RESULT_GRID = 'grid content-start gap-3 grid-cols-[repeat(auto-fit,minmax(22rem,1fr))]';

/**
 * The text lives as long as the window, like the JSON page's: nothing is saved.
 */
export default function DecoderPage() {
  const { t } = useTranslation();
  const [direction, setDirection] = useState<Direction>('decode');
  const [text, setText] = useState('');
  const [layers, setLayers] = useState<Layer[]>([]);
  const decodings = useDecodings(text);

  function changeText(next: string) {
    setText(next);
    setLayers([]);
  }

  function changeDirection(next: Direction) {
    setDirection(next);
    setLayers([]);
  }

  function decodeAgain(format: Decoding, next: string) {
    setLayers([...layers, { format, before: text }]);
    setText(next);
  }

  function goBackTo(index: number) {
    const layer = layers[index];
    if (layer === undefined) return;

    setText(layer.before);
    setLayers(layers.slice(0, index));
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="flex min-w-0 items-center gap-3">
        <DirectionPicker direction={direction} onChange={changeDirection} />
        <LayerTrail layers={layers} onGoBack={goBackTo} />
      </div>
      <div className="grid min-h-0 flex-1 gap-4 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
        <InputPanel text={text} direction={direction} decodings={decodings} onChange={changeText} />
        <section aria-label={t(`decoder.results.${direction}`)} className="flex min-h-0 flex-col gap-1.5">
          <div className={PANEL_HEADER}>{t(`decoder.results.${direction}`)}</div>
          <div className="min-h-0 flex-1 overflow-y-auto">
            {text.trim() === '' ? (
              <EmptyResults title={t(`decoder.empty.${direction}`)} hint={t('decoder.empty.hint')} />
            ) : (
              <Results direction={direction} text={text} decodings={decodings} onAgain={decodeAgain} />
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

/**
 * Decoding may unzip, which only the browser's streams do, so the results arrive a moment after the text.
 */
function useDecodings(text: string): FoundDecoding[] | undefined {
  const { t, errorText } = useTranslation();
  const [decoded, setDecoded] = useState<{ text: string; decodings: FoundDecoding[] }>();

  useEffect(() => {
    let isCurrent = true;

    decodeAll(text)
      .then((decodings) => {
        if (isCurrent) setDecoded({ text, decodings });
      })
      .catch((error: unknown) => toast.error(t('decoder.noneFound.title'), { description: errorText(error) }));

    return () => {
      isCurrent = false;
    };
  }, [text, t, errorText]);

  return decoded?.text === text ? decoded.decodings : undefined;
}

function DirectionPicker({ direction, onChange }: { direction: Direction; onChange: (next: Direction) => void }) {
  const { t } = useTranslation();

  function change(value: string) {
    const picked = DIRECTIONS.find((option) => option === value);
    if (picked !== undefined) onChange(picked);
  }

  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      value={direction}
      onValueChange={change}
      aria-label={t('decoder.directions.label')}
      className="shrink-0"
    >
      {DIRECTIONS.map((option) => {
        const Icon = DIRECTION_ICONS[option];

        return (
          <ToggleGroupItem key={option} value={option} className="px-3 data-[state=on]:bg-selected">
            <Icon aria-hidden />
            {t(`decoder.directions.${option}`)}
          </ToggleGroupItem>
        );
      })}
    </ToggleGroup>
  );
}

function LayerTrail({ layers, onGoBack }: { layers: Layer[]; onGoBack: (index: number) => void }) {
  const { t } = useTranslation();
  if (layers.length === 0) return null;

  return (
    <nav aria-label={t('decoder.trail')} className="flex min-w-0 items-center gap-1 text-muted-foreground text-xs">
      <TrailButton onClick={() => onGoBack(0)}>{t('decoder.original')}</TrailButton>
      {layers.map((layer, index) => {
        const name = t(`decoder.formats.${layer.format}`);

        return (
          <Fragment key={layer.before}>
            <ChevronRight aria-hidden className="size-3 shrink-0" />
            {index === layers.length - 1 ? (
              <span className="truncate px-1.5 font-medium text-foreground">{name}</span>
            ) : (
              <TrailButton onClick={() => onGoBack(index + 1)}>{name}</TrailButton>
            )}
          </Fragment>
        );
      })}
    </nav>
  );
}

function TrailButton({ onClick, children }: { onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="truncate rounded-sm px-1.5 py-0.5 hover:bg-accent hover:text-foreground"
    >
      {children}
    </button>
  );
}

type InputPanelProps = {
  text: string;
  direction: Direction;
  decodings: FoundDecoding[] | undefined;
  onChange: (text: string) => void;
};

function InputPanel({ text, direction, decodings, onChange }: InputPanelProps) {
  const { t } = useTranslation();

  return (
    <section aria-label={t('decoder.input')} className="flex min-h-0 flex-col gap-1.5">
      <div className={PANEL_HEADER}>
        <span className="truncate">{t('decoder.input')}</span>
        <div className="ml-auto flex gap-0.5">
          <ToolButton label={t('decoder.clear')} isDisabled={text === ''} onClick={() => onChange('')}>
            <Trash2 aria-hidden />
          </ToolButton>
        </div>
      </div>
      <Textarea
        value={text}
        onChange={(event) => onChange(event.target.value)}
        aria-label={t('decoder.input')}
        placeholder={t('decoder.placeholder')}
        spellCheck={false}
        className="field-sizing-fixed min-h-32 flex-1 resize-none break-all bg-card p-3 font-mono md:text-sm dark:bg-card"
      />
      <StatusLine text={text} direction={direction} decodings={decodings} />
    </section>
  );
}

function StatusLine({ text, direction, decodings }: Omit<InputPanelProps, 'onChange'>) {
  const { t } = useTranslation();
  if (text === '') return <p className="text-muted-foreground text-xs">{t('decoder.nothingSaved')}</p>;

  const characters = t('decoder.characters', { count: [...text].length });
  const detail =
    direction === 'encode'
      ? t('decoder.bytes', { count: utf8Length(text) })
      : t('decoder.found', { count: decodings?.length ?? 0 });

  return <p className="text-muted-foreground text-xs">{`${characters} · ${detail}`}</p>;
}

type ResultsProps = {
  direction: Direction;
  text: string;
  decodings: FoundDecoding[] | undefined;
  onAgain: (format: Decoding, next: string) => void;
};

function Results({ direction, text, decodings, onAgain }: ResultsProps) {
  const { t } = useTranslation();

  if (direction === 'encode') {
    return (
      <div className={RESULT_GRID}>
        {encodeAll(text).map(({ format, encoded }) => (
          <ResultCard key={format} title={t(`decoder.formats.${format}`)} copied={encoded}>
            <ResultText>{encoded}</ResultText>
          </ResultCard>
        ))}
      </div>
    );
  }

  if (decodings === undefined) return null;
  if (decodings.length === 0) {
    return <EmptyResults title={t('decoder.noneFound.title')} hint={t('decoder.noneFound.hint')} />;
  }

  return <DecodedResults decodings={decodings} onAgain={onAgain} />;
}

type DecodedResultsProps = Pick<ResultsProps, 'onAgain'> & { decodings: FoundDecoding[] };

function DecodedResults({ decodings, onAgain }: DecodedResultsProps) {
  const { t } = useTranslation();
  const skipped = DECODINGS.length - decodings.length;

  return (
    <div className="flex flex-col gap-3">
      <div className={RESULT_GRID}>
        {decodings.map((found, index) => (
          <DecodedCard
            key={found.format}
            found={found}
            isBest={index === 0}
            onAgain={(next) => onAgain(found.format, next)}
          />
        ))}
      </div>
      {skipped > 0 && <p className="px-1 text-muted-foreground text-xs">{t('decoder.skipped', { count: skipped })}</p>}
    </div>
  );
}

function EmptyResults({ title, hint }: { title: string; hint: string }): ReactNode {
  return (
    <div className="flex h-full min-h-60 flex-col items-center justify-center gap-1 rounded-xl border border-dashed px-6 text-center text-muted-foreground text-sm">
      <span className="mb-2 grid size-11 place-items-center rounded-xl bg-muted">
        <CornerDownRight aria-hidden className="size-5" />
      </span>
      <span className="font-medium text-foreground">{title}</span>
      <span className="max-w-80">{hint}</span>
    </div>
  );
}

type Direction = (typeof DIRECTIONS)[number];

type Layer = { format: Decoding; before: string };
