import { describe, expect, it } from 'vitest';
import { expressionAt } from './hover-expression.ts';

describe('expressionAt', () => {
  const line = '  const name = this.user?.profile.name + load().total;';

  it('takes the member chain up to the hovered word', () => {
    expect(expressionAt(line, line.indexOf('user') + 1)).toBe('this.user');
    expect(expressionAt(line, line.indexOf('profile'))).toBe('this.user?.profile');
    expect(expressionAt(line, line.indexOf('name +') + 2)).toBe('this.user?.profile.name');
  });

  it('reads the word just before the caret', () => {
    expect(expressionAt(line, line.indexOf('this') + 4)).toBe('this');
  });

  it('skips members of calls, numbers and blanks', () => {
    expect(expressionAt(line, line.indexOf('total'))).toBeUndefined();
    expect(expressionAt('x = 42;', 5)).toBeUndefined();
    expect(expressionAt('a  =  b', 2)).toBeUndefined();
  });
});
