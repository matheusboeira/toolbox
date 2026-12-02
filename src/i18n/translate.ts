import messages from './locales/pt-BR.json';

export const LOCALE = 'pt-BR';

const pluralRules = new Intl.PluralRules(LOCALE);
const numberFormat = new Intl.NumberFormat(LOCALE);

const isPlural = (value: unknown): value is PluralForms =>
  typeof value === 'object' && value !== null && 'other' in value;

function lookup(path: string): unknown {
  let node: unknown = messages;

  for (const part of path.split('.')) {
    if (typeof node !== 'object' || node === null) return undefined;
    node = (node as Record<string, unknown>)[part];
  }

  return node;
}

function pick(forms: PluralForms, count: number): string {
  if (count === 0 && forms.zero !== undefined) return forms.zero;

  return forms[pluralRules.select(count) as keyof PluralForms] ?? forms.other;
}

function interpolate(text: string, params: MessageParams): string {
  return text.replace(/\{(\w+)\}/g, (placeholder, name: string) => {
    const value = params[name];
    if (value === undefined) return placeholder;

    return typeof value === 'number' ? numberFormat.format(value) : value;
  });
}

export function t(key: MessageKey, params: MessageParams = {}): string {
  const message = lookup(key);
  const text = isPlural(message) ? pick(message, Number(params.count ?? 0)) : message;

  return typeof text === 'string' ? interpolate(text, params) : key;
}

/**
 * The Rust side rejects with an error code (`path-not-found`); anything else is a failure it did not foresee.
 */
export function errorText(error: unknown): string {
  const code = String(error);

  return typeof lookup(`errors.${code}`) === 'string' ? t(`errors.${code}` as MessageKey) : t('errors.unknown');
}

type PluralForms = { zero?: string; one?: string; few?: string; many?: string; other: string };

type MessagePaths<Node, Prefix extends string = ''> = {
  [Key in keyof Node & string]: Node[Key] extends string
    ? `${Prefix}${Key}`
    : Node[Key] extends { other: string }
      ? `${Prefix}${Key}`
      : MessagePaths<Node[Key], `${Prefix}${Key}.`>;
}[keyof Node & string];

export type MessageParams = Readonly<Record<string, string | number>>;

export type MessageKey = MessagePaths<typeof messages>;
