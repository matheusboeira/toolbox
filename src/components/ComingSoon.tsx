import { Badge } from '@/components/ui/badge.tsx';
import { Card, CardContent } from '@/components/ui/card.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';

export type ComingSoonProps = {
  plan: string;
};

export function ComingSoon({ plan }: ComingSoonProps) {
  const { t } = useTranslation();

  return (
    <Card className="border-dashed">
      <CardContent className="flex flex-col items-start gap-3">
        <Badge variant="secondary">{t('app.soon')}</Badge>
        <p className="max-w-prose text-muted-foreground text-sm">{plan}</p>
      </CardContent>
    </Card>
  );
}
