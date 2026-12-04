/**
 * The three columns share one card with a 40 px header, so the files, the code and the side panel line up.
 */
export const PANEL_CARD = 'flex min-h-0 flex-col gap-0 overflow-hidden rounded-xl border bg-card';

export const PANEL_TABS = 'w-full shrink-0 justify-start gap-0.5 border-b px-1.5 py-0 group-data-horizontal/tabs:h-10';

export const PANEL_TAB =
  'relative h-full flex-none rounded-none px-2.5 group-data-horizontal/tabs:after:bottom-0 after:bg-primary';

/**
 * The header of a column without tabs, as tall as the tab rows of the others.
 */
export const PANEL_HEADER = 'flex h-10 shrink-0 items-center gap-2 border-b px-3 text-xs';

export const PANEL_CONTENT = 'flex min-h-0 flex-1 flex-col gap-2 p-2 text-xs outline-none';

/**
 * Every filter and text field in the three columns, so they line up at one height and one type size.
 */
export const PANEL_FIELD = 'h-7 text-xs md:text-xs';

export const PANEL_FOOTER = 'flex items-center gap-2 border-t pt-2 text-muted-foreground';

export const TAB_COUNT = 'absolute top-1.5 right-0 min-w-4 rounded-full px-1 text-[0.65rem] leading-4 tabular-nums';
