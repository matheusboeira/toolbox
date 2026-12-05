import { cn } from 'cn';
import { Copy, CornerDownRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { ToolButton } from '@/components/ToolButton.tsx';
import { Button } from '@/components/ui/button.tsx';
import { LOCALE } from '@/i18n/translate.ts';
import { useTranslation } from '@/i18n/useTranslation.ts';
import { copyToClipboard } from '../debugger/CopyMenu.tsx';
import { type Decoded, type FoundDecoding, nextInput } from './codecs.ts';

const MILLISECONDS_PER_DAY = 86_400_000;

const dateText = (milliseconds: number): string =>
  new Intl.DateTimeFormat(LOCALE, { dateStyle: 'medium', timeStyle: 'short' }).format(milliseconds);

const relativeDays = (milliseconds: number): string =>
  new Intl.RelativeTimeFormat(LOCALE, { numeric: 'auto' }).format(
    Math.round((milliseconds - Date.now()) / MILLISECONDS_PER_DAY),
    'day',
  );

type ResultCardProps = {
  title: string;
  note?: string | undefined;
  isBest?: boolean;
  isWide?: boolean;
  copied: string;
  actions?: ReactNode;
  children: ReactNode;
};

export function ResultCard({
  title,
  note,
  isBest = false,
  isWide = false,
  copied,
  actions,
  children,
}: ResultCardProps) {
  const { t } = useTranslation();

  return (
    <article
      className={cn(
        'flex max-h-96 min-h-44 flex-col overflow-hidden rounded-xl border bg-card',
        isBest && 'border-primary/40',
        isWide && 'col-span-full',
      )}
    >
      <header className="flex h-11 shrink-0 items-center gap-2 border-b pr-2 pl-4">
        <h3 className="shrink-0 font-semibold text-sm">{title}</h3>
        {isBest && (
          <span className="shrink-0 rounded-full bg-primary/10 px-2 font-medium text-primary-ink text-xs">
            {t('decoder.best')}
          </span>
        )}
        {note !== undefined && <span className="truncate text-muted-foreground text-xs">{note}</span>}
        <div className="ml-auto flex shrink-0 items-center gap-0.5">
          {actions}
          <ToolButton label={t('decoder.copy')} onClick={() => copyToClipboard(copied)}>
            <Copy aria-hidden />
          </ToolButton>
        </div>
      </header>
      {children}
    </article>
  );
}

export function ResultText({ children }: { children: ReactNode }) {
  return (
    <pre className="min-h-0 flex-1 overflow-auto whitespace-pre-wrap break-all p-4 font-mono text-sm">{children}</pre>
  );
}

type DecodedCardProps = { found: FoundDecoding; isBest: boolean; onAgain: (text: string) => void };

export function DecodedCard({ found, isBest, onAgain }: DecodedCardProps) {
  const { t } = useTranslation();
  const { format, decoded } = found;
  const next = nextInput(decoded);
  const note = useNote(decoded);
  const again =
    next === undefined ? undefined : (
      <Button type="button" variant="ghost" size="xs" title={t('decoder.again')} onClick={() => onAgain(next)}>
        <CornerDownRight aria-hidden />
        {t('decoder.again')}
      </Button>
    );

  return (
    <ResultCard
      title={t(`decoder.formats.${format}`)}
      note={note}
      isBest={isBest}
      isWide={decoded.kind === 'jwt'}
      copied={next ?? new Date(decoded.kind === 'time' ? decoded.ms : 0).toISOString()}
      actions={again}
    >
      <DecodedBody decoded={decoded} />
    </ResultCard>
  );
}

function useNote(decoded: Decoded): string | undefined {
  const { t } = useTranslation();
  if (decoded.kind === 'jwt') {
    return t('decoder.jwt.unverified', { algorithm: decoded.algorithm ?? t('decoder.jwt.noAlgorithm') });
  }

  return decoded.kind === 'time' ? t(`decoder.time.${decoded.unit}`) : undefined;
}

function DecodedBody({ decoded }: { decoded: Decoded }) {
  if (decoded.kind === 'text') return <ResultText>{decoded.text}</ResultText>;
  if (decoded.kind === 'jwt') {
    return <JwtParts header={decoded.header} payload={decoded.payload} expiresMs={decoded.expiresMs} />;
  }

  return (
    <ResultText>
      {`${dateText(decoded.ms)}, ${relativeDays(decoded.ms)}\n${new Date(decoded.ms).toISOString()}`}
    </ResultText>
  );
}

type JwtPartsProps = { header: string; payload: string; expiresMs: number | undefined };

function JwtParts({ header, payload, expiresMs }: JwtPartsProps) {
  const { t } = useTranslation();
  const isExpired = expiresMs !== undefined && expiresMs < Date.now();

  return (
    <div className="grid min-h-0 flex-1 overflow-auto md:grid-cols-2 md:divide-x max-md:divide-y">
      <JwtPart label={t('decoder.jwt.header')} json={header} />
      <JwtPart label={t('decoder.jwt.payload')} json={payload}>
        {expiresMs !== undefined && (
          <p className={cn('px-4 pb-4 text-sm', isExpired ? 'text-destructive' : 'text-running')}>
            {t(isExpired ? 'decoder.jwt.expired' : 'decoder.jwt.expires', {
              date: dateText(expiresMs),
              relative: relativeDays(expiresMs),
            })}
          </p>
        )}
      </JwtPart>
    </div>
  );
}

function JwtPart({ label, json, children }: { label: string; json: string; children?: ReactNode }) {
  return (
    <section aria-label={label} className="flex min-w-0 flex-col">
      <h4 className="px-4 pt-3 text-muted-foreground text-xs">{label}</h4>
      <ResultText>{json}</ResultText>
      {children}
    </section>
  );
}
