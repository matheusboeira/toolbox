/**
 * A value saved by an older version, or edited by hand, falls back instead of breaking the page.
 */
export function storedValue<Value>(
  saved: string | undefined,
  fallback: Value,
  isValue: (value: unknown) => value is Value,
): Value {
  if (saved === undefined) return fallback;

  try {
    const parsed: unknown = JSON.parse(saved);

    return isValue(parsed) ? parsed : fallback;
  } catch (error) {
    if (error instanceof SyntaxError) return fallback;
    throw error;
  }
}

export const isOneOf =
  <Item extends string>(list: readonly Item[]) =>
  (value: unknown): value is Item =>
    list.some((item) => item === value);

export const isString = (value: unknown): value is string => typeof value === 'string';

export const isBoolean = (value: unknown): value is boolean => typeof value === 'boolean';

export const isRecordOf =
  <Item>(isItem: (value: unknown) => value is Item) =>
  (value: unknown): value is Record<string, Item> =>
    typeof value === 'object' && value !== null && !Array.isArray(value) && Object.values(value).every(isItem);

export const isListOf =
  <Item>(isItem: (value: unknown) => value is Item) =>
  (value: unknown): value is Item[] =>
    Array.isArray(value) && value.every(isItem);

/**
 * Every field of `example` is present with the same `typeof`, so nested lists and objects need their own check.
 */
export const hasShapeOf =
  <Shape extends object>(example: Shape) =>
  (value: unknown): value is Shape =>
    typeof value === 'object' &&
    value !== null &&
    Object.entries(example).every(([key, field]) => typeof Reflect.get(value, key) === typeof field);
