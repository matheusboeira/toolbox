import type { RemoteValue } from './scripts.ts';

/**
 * Where an edited value lives: a variable of a scope in the paused frame, or a property of an object.
 */
export type VariableOwner = { type: 'scope'; scopeNumber: number } | { type: 'object'; objectId: string };

export type CallArgument = { value?: unknown; objectId?: string; unserializableValue?: string };

export type ExceptionDetails = { text: string; exception?: RemoteValue };

/**
 * The browser only changes these scope types in place.
 */
export const EDITABLE_SCOPE_TYPES = ['local', 'closure', 'catch'] as const;

export const SET_PROPERTY = 'function (name, value) { this[name] = value; }';

/**
 * Parentheses make `{ id: 1 }` an object instead of a block; the line break keeps a trailing `//` comment inside.
 */
export const asExpression = (text: string): string => `(${text}\n)`;

export function callArgument(remote: RemoteValue): CallArgument {
  if (remote.unserializableValue !== undefined) return { unserializableValue: remote.unserializableValue };
  if (remote.objectId !== undefined) return { objectId: remote.objectId };
  if (remote.type === 'undefined') return {};

  return { value: remote.value };
}

export function exceptionMessage(details: ExceptionDetails): string {
  return details.exception?.description ?? details.text;
}

/**
 * Objects show a summary like `Array(3)`, which is no expression; they start empty instead.
 */
export const initialEditText = (value: string, isObject: boolean): string => (isObject ? '' : value);

export const isEditableScope = (type: string): boolean => EDITABLE_SCOPE_TYPES.some((editable) => editable === type);
