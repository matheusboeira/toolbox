import { ThemeToggle } from '@/components/ThemeToggle.tsx';
import { useTranslation } from '@/i18n/useTranslation.ts';
import type { AppPage } from '@/lib/app-pages.ts';

export type TopBarProps = {
  page: AppPage;
};

export function TopBar({ page }: TopBarProps) {
  const { t } = useTranslation();

  return (
    <div className="flex items-center justify-between gap-3 border-border border-b px-4 py-3 md:px-6">
      <p className="flex min-w-0 items-center gap-2 text-sm">
        <span className="hidden text-muted-foreground text-xs xl:inline">{t('app.title')}</span>
        <span aria-hidden className="hidden text-muted-foreground xl:inline">
          /
        </span>
        <span className="truncate font-medium">{t(`pages.${page}.title`)}</span>
      </p>
      <div className="flex min-w-0 items-center gap-2">
        <ThemeToggle />
      </div>
    </div>
  );
}
