import { describe, expect, it } from 'vitest';
import { findTools } from './tool-search.ts';

const TOOLS = [
  { id: 'debugger', title: 'Debugger', description: 'Depure o front-end aberto no Edge ou no Chrome.' },
  {
    id: 'search',
    title: 'Busca no Sistema',
    description: 'Encontre arquivos pelo nome, ou texto dentro do seu código.',
  },
  { id: 'json', title: 'JSON', description: 'Formate, valide e navegue por um JSON colado.' },
];

const ids = (query: string) => findTools(query, TOOLS).map((tool) => tool.id);

describe('findTools', () => {
  it('keeps every tool in its order for an empty query', () => {
    expect(ids('')).toEqual(['debugger', 'search', 'json']);
  });

  it('finds a name by scattered letters and marks them', () => {
    expect(findTools('dbg', TOOLS)).toEqual([
      {
        id: 'debugger',
        titleRanges: [
          [0, 1],
          [2, 3],
          [4, 5],
        ],
        descriptionRanges: [],
      },
    ]);
  });

  it('puts a name match before a description match, ignoring accents', () => {
    expect(ids('codigo')).toEqual(['search']);
    expect(ids('json')).toEqual(['json']);
    expect(ids('no')).toEqual(['search', 'debugger']);
    expect(findTools('no', TOOLS)[0]?.descriptionRanges).toEqual([]);
  });

  it('takes a description only when it holds the query as typed', () => {
    expect(ids('arquivos')).toEqual(['search']);
    expect(ids('dpfrnt')).toEqual([]);
  });
});
