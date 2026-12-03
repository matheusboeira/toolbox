export const ROOT_ID = '[]';

const IDENTIFIER = /^[A-Za-z_$][\w$]*$/;

export const pathId = (path: JsonPath): string => JSON.stringify(path);

/**
 * The visible rows, in reading order: a container's children follow it only while it is open.
 */
export function jsonRows(value: unknown, openIds: ReadonlySet<string>): JsonRow[] {
  const rows: JsonRow[] = [];
  addRows(rows, [], value, openIds);

  return rows;
}

function addRows(rows: JsonRow[], path: JsonPath, value: unknown, openIds: ReadonlySet<string>) {
  const id = pathId(path);
  const children = childrenOf(value);
  const isOpen = children !== undefined && openIds.has(id);
  rows.push({ id, path, value, childCount: children?.length, isOpen });
  if (!isOpen) return;

  for (const [key, child] of children) addRows(rows, [...path, key], child, openIds);
}

function childrenOf(value: unknown): (readonly [JsonKey, unknown])[] | undefined {
  if (Array.isArray(value)) return value.map((item, index) => [index, item] as const);
  if (typeof value === 'object' && value !== null) return Object.entries(value);

  return undefined;
}

export function containerIds(value: unknown, path: JsonPath = []): string[] {
  const children = childrenOf(value);
  if (children === undefined) return [];

  return [pathId(path), ...children.flatMap(([key, child]) => containerIds(child, [...path, key]))];
}

/**
 * The path as JavaScript reads it, from `$`, the whole document.
 */
export function pathText(path: JsonPath): string {
  return path.reduce<string>((text, key) => {
    if (typeof key === 'number') return `${text}[${key}]`;

    return IDENTIFIER.test(key) ? `${text}.${key}` : `${text}[${JSON.stringify(key)}]`;
  }, '$');
}

export type JsonKey = string | number;

export type JsonPath = readonly JsonKey[];

/**
 * `childCount` is undefined for a value that holds no others.
 */
export type JsonRow = { id: string; path: JsonPath; value: unknown; childCount: number | undefined; isOpen: boolean };
