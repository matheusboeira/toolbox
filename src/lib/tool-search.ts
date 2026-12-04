import { type FuzzyMatch, fuzzyMatch } from '@/lib/fuzzy.ts';

/**
 * Tools whose name matches come first, best first, then those whose description holds the query as typed: a long
 * description has the letters of almost any query somewhere, scattered. Only the text that found a tool is marked.
 */
export function findTools<Id>(query: string, tools: readonly ToolText<Id>[]): FoundTool<Id>[] {
  return tools
    .flatMap((tool, index) => {
      const title = fuzzyMatch(query, tool.title);
      const description = fuzzyMatch(query, tool.description);
      const isDescriptionFound = title === undefined && description !== undefined && description.ranges.length <= 1;
      if (title === undefined && !isDescriptionFound) return [];

      const rank = title === undefined ? 1 : 0;
      const score = title?.score ?? description?.score ?? 0;
      const found = {
        id: tool.id,
        titleRanges: title?.ranges ?? [],
        descriptionRanges: isDescriptionFound ? description.ranges : [],
      };

      return [{ found, rank, score, index }];
    })
    .sort((left, right) => left.rank - right.rank || right.score - left.score || left.index - right.index)
    .map(({ found }) => found);
}

export type ToolText<Id> = { id: Id; title: string; description: string };

export type FoundTool<Id> = { id: Id; titleRanges: FuzzyMatch['ranges']; descriptionRanges: FuzzyMatch['ranges'] };
