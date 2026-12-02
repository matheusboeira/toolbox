import { AppWindow, FileText, type LucideIcon, Search, TextSearch } from 'lucide-react';
import type { SearchMode } from '@/api/search.ts';

export const MODE_ICONS: Readonly<Record<SearchMode, LucideIcon>> = {
  all: Search,
  apps: AppWindow,
  documents: FileText,
  content: TextSearch,
};
