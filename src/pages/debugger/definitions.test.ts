import { describe, expect, it } from 'vitest';
import { declarationLine, definitionOf, importSpecifier, moduleUrl, wordAt, wordSpan } from './definitions.ts';
import type { Source } from './scripts.ts';

const FORM = [
  "import { type SignIn, SignInSchema } from './sign-in.schema'",
  'import {',
  '  useForms,',
  '  FormMode,',
  "} from '@/hooks/use-forms'",
  '',
  'export const SignInForm = () => {',
  '  const { signIn } = useAuth()',
  '  const { form } = useForms<SignIn>({',
  '    schema: SignInSchema,',
  '    onSubmit: async (data) => {',
  '      await signIn.mutateAsync(data)',
  '    },',
  '  })',
  '}',
];

const SERVICE = [
  '@Injectable()',
  'export class AuthService {',
  '  private token = ""',
  '  constructor(',
  '    private readonly http: HttpClient,',
  '  ) {}',
  '',
  '  login(user: string): Observable<void> {',
  '    this.save(user)',
  '    return this.http.post(url, user)',
  '  }',
  '',
  '  private save(user: string) {',
  '    this.token = user',
  '  }',
  '}',
];

describe('wordAt', () => {
  it('finds the word under the caret and the name before its dot', () => {
    expect(wordAt('    this.save(user)', 10)).toEqual({ name: 'save', owner: 'this' });
    expect(wordAt('  await signIn.mutateAsync(data)', 8)).toEqual({ name: 'signIn', owner: undefined });
    expect(wordAt('  user?.name', 9)).toEqual({ name: 'name', owner: 'user' });
    expect(wordAt('  a + b', 4)).toBeUndefined();
  });

  it('spans the whole word from either half of a character', () => {
    expect(wordSpan('  signIn.go', 2)).toEqual({ start: 2, end: 8 });
    expect(wordSpan('  signIn.go', 8)).toEqual({ start: 2, end: 8 });
  });
});

describe('declarationLine', () => {
  it('finds variables, destructured names and parameters', () => {
    expect(declarationLine(FORM, 'signIn', 11)).toBe(7);
    expect(declarationLine(FORM, 'data', 11)).toBe(10);
    expect(declarationLine(FORM, 'SignInForm', 11)).toBe(6);
  });

  it('finds imports, on one line or across several', () => {
    expect(declarationLine(FORM, 'SignInSchema', 9)).toBe(0);
    expect(declarationLine(FORM, 'useForms', 8)).toBe(2);
  });

  it('finds class members and constructor parameters, not calls', () => {
    expect(declarationLine(SERVICE, 'save', 8)).toBe(12);
    expect(declarationLine(SERVICE, 'token', 13)).toBe(2);
    expect(declarationLine(SERVICE, 'http', 9)).toBe(4);
    expect(declarationLine(SERVICE, 'login', 0)).toBe(7);
    expect(declarationLine(SERVICE, 'post', 9)).toBeUndefined();
  });
});

describe('importSpecifier', () => {
  it('reads the module of the import a line belongs to', () => {
    expect(importSpecifier(FORM, 0)).toBe('./sign-in.schema');
    expect(importSpecifier(FORM, 3)).toBe('@/hooks/use-forms');
    expect(importSpecifier(FORM, 7)).toBeUndefined();
  });
});

describe('moduleUrl', () => {
  const urls = [
    'http://localhost:9090/src/pages/auth/sign-in/sign-in.schema.ts',
    'http://localhost:9090/src/hooks/use-forms/index.ts',
  ];
  const from = 'http://localhost:9090/src/pages/auth/sign-in/sign-in.form.tsx';

  it('resolves relative imports, aliases and folder indexes', () => {
    expect(moduleUrl(from, './sign-in.schema', urls)).toBe(urls[0]);
    expect(moduleUrl(from, '@/hooks/use-forms', urls)).toBe(urls[1]);
    expect(moduleUrl(from, 'react', urls)).toBeUndefined();
  });
});

describe('definitionOf', () => {
  const source = (url: string, lines: string[]): Source => ({ url, scriptId: url, sourceIndex: 0, lines });
  const formUrl = 'http://localhost:9090/src/pages/auth/sign-in/sign-in.form.tsx';
  const schemaUrl = 'http://localhost:9090/src/pages/auth/sign-in/sign-in.schema.ts';
  const sources = new Map([
    [formUrl, source(formUrl, FORM)],
    [schemaUrl, source(schemaUrl, ['import { z } from "zod"', '', 'export const SignInSchema = z.object({})'])],
  ]);

  it('follows an import into the loaded file that exports the name', () => {
    expect(definitionOf(sources, formUrl, 9, { name: 'SignInSchema', owner: undefined })).toEqual({
      url: schemaUrl,
      line: 2,
    });
  });

  it('stays in the file when the import is not loaded, and leaves members of other objects alone', () => {
    expect(definitionOf(sources, formUrl, 8, { name: 'useForms', owner: undefined })).toEqual({
      url: formUrl,
      line: 2,
    });
    expect(definitionOf(sources, formUrl, 11, { name: 'mutateAsync', owner: 'signIn' })).toBeUndefined();
  });
});
