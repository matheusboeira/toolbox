export const withWatch = (expressions: readonly string[], text: string): string[] => {
  const expression = text.trim();

  return expression === '' || expressions.includes(expression) ? [...expressions] : [...expressions, expression];
};
