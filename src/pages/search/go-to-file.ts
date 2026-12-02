import { toast } from 'sonner';
import { type OpenerInfo, openersFor, openWith } from '@/api/search.ts';

export function openFileWith(opener: OpenerInfo, path: string, line: number | undefined): void {
  openWith(opener.id, path, line)
    .then(() => toast.success(opener.label, { description: path }))
    .catch((error: unknown) => toast.error(`${opener.label} failed`, { description: String(error) }));
}

export function goToFile(path: string, line: number | undefined): void {
  openersFor(path)
    .then(([opener]) => {
      if (opener !== undefined) openFileWith(opener, path, line);
    })
    .catch((error: unknown) => toast.error('Could not open the file', { description: String(error) }));
}
