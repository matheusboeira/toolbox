import { Badge } from '@/components/ui/badge.tsx';
import { Card, CardContent } from '@/components/ui/card.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { UpcomingPage } from '@/lib/app-pages.ts';

const FEATURES = ['first', 'second', 'third'] as const;

export type ComingSoonProps = {
  page: UpcomingPage;
};

export function ComingSoon({ page }: ComingSoonProps) {
  const { t } = useTranslation();

  return (
    <Card className="border-dashed">
      <CardContent className="flex flex-col items-start gap-3">
        <Badge variant="secondary">{t('app.soon')}</Badge>
        <ul className="flex max-w-prose list-disc flex-col gap-1 pl-5 text-muted-foreground text-sm">
          {FEATURES.map((feature) => (
            <li key={feature}>{t(`pages.${page}.features.${feature}`)}</li>
          ))}
        </ul>
      </CardContent>
    </Card>
  );
}
