const IDENTIFIER_CHARACTER = /[\w$]/;

/**
 * A chain like `user.profile?.name` ending at the caret's word; a member of a call (`load().name`) is left out.
 */
const MEMBER_CHAIN_END = /(?<![\w$.])(?:[A-Za-z_$][\w$]*\??\.)*[A-Za-z_$][\w$]*$/;

/**
 * `column` is a caret position, which lands after a character when the pointer is on its right half.
 */
export function expressionAt(text: string, column: number): string | undefined {
  const at = IDENTIFIER_CHARACTER.test(text.charAt(column)) ? column : column - 1;
  if (at < 0 || !IDENTIFIER_CHARACTER.test(text.charAt(at))) return undefined;

  const wordEnd = at + text.slice(at).search(/[^\w$]|$/);

  return MEMBER_CHAIN_END.exec(text.slice(0, wordEnd))?.[0];
}
