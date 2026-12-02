export function pushRecent<Item>(
  list: readonly Item[],
  item: Item,
  isReplaced: (kept: Item) => boolean,
  limit: number,
): Item[] {
  return [item, ...list.filter((kept) => !isReplaced(kept))].slice(0, limit);
}
