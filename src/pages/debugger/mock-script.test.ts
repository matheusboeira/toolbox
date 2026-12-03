import { describe, expect, it } from 'vitest';
import { jsonErrorLine, parsedBody, runMockScript, type ScriptInput } from './mock-script.ts';

const INPUT: ScriptInput = {
  method: 'GET',
  url: 'http://localhost/api/user?id=7',
  requestHeaders: {},
  requestBody: undefined,
  responseHeaders: {},
  responseBody: { name: 'real', items: [1, 2, 3] },
};

describe('runMockScript', () => {
  it('turns what the script returns into the body, reading the real response and the request', async () => {
    const script =
      "return { ...responseBody, items: responseBody.items.slice(0, 1), id: new URL(url).searchParams.get('id') };";

    expect(await runMockScript(script, INPUT)).toBe('{"name":"real","items":[1],"id":"7"}');
  });

  it('sends a returned text as it is, and nothing for no return', async () => {
    expect(await runMockScript("return 'plain';", INPUT)).toBe('plain');
    expect(await runMockScript('await Promise.resolve();', INPUT)).toBe('');
  });

  it('rejects with the error the script made', async () => {
    await expect(runMockScript('return responseBody.missing.value;', INPUT)).rejects.toThrow(TypeError);
    await expect(runMockScript('return {', INPUT)).rejects.toThrow(SyntaxError);
  });
});

describe('parsedBody', () => {
  it('parses JSON and keeps any other text', () => {
    expect(parsedBody('{"a":1}')).toEqual({ a: 1 });
    expect(parsedBody('<html>')).toBe('<html>');
    expect(parsedBody('')).toBeUndefined();
  });
});

describe('jsonErrorLine', () => {
  it('finds the line where the JSON breaks', () => {
    expect(jsonErrorLine('{\n  "a": 1\n  "b": 2\n}')).toBe(3);
    expect(jsonErrorLine('{\n  "a": 1')).toBe(2);
    expect(jsonErrorLine('{"a": 1}')).toBeUndefined();
    expect(jsonErrorLine('  ')).toBeUndefined();
  });
});
