import { Skeleton } from '@/components/ui/skeleton.tsx';

export function PageSkeleton() {
  return (
    <div aria-hidden className="flex min-h-0 flex-1 flex-col gap-3">
      <Skeleton className="h-9 w-full max-w-xl" />
      <div className="flex min-h-0 flex-1 gap-3">
        <Skeleton className="w-64" />
        <Skeleton className="flex-1" />
      </div>
    </div>
  );
}
