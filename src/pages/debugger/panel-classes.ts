/**
 * The three columns share one card with a 40 px header, so the files, the code and the side panel line up.
 */
export const PANEL_CARD = 'flex min-h-0 flex-col gap-0 overflow-hidden rounded-xl border bg-card';

export const PANEL_TABS = 'w-full shrink-0 justify-start gap-0.5 border-b px-1.5 py-0 group-data-horizontal/tabs:h-10';

export const PANEL_TAB =
  'group/tab relative h-full flex-none rounded-none px-2.5 group-data-horizontal/tabs:after:bottom-0 after:bg-primary';

/**
 * Only the current tab names itself; the others keep to their icon, named in their tooltip.
 */
export const TAB_LABEL = 'hidden text-xs group-data-[state=active]/tab:inline';

export const PANEL_CONTENT = 'flex min-h-0 flex-1 flex-col gap-2 p-2 text-xs outline-none';

/**
 * Every filter and text field in the three columns, so they line up at one height and one type size.
 */
export const PANEL_FIELD = 'h-7 text-xs md:text-xs';

export const PANEL_FOOTER = 'flex items-center gap-2 border-t pt-2 text-muted-foreground';

export const TAB_COUNT = 'min-w-4 rounded-full px-1 text-[0.65rem] leading-4 tabular-nums';
