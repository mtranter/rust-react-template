import { getSearchOptions } from "@/api/@tanstack/react-query.gen";
import type { SearchEntry } from "@/api/types.gen";
import { useDebouncedValue } from "@/hooks/use-debounced-input";
import { keepPreviousData, useQuery } from "@tanstack/react-query";

/** The server's minimum: a shorter query asks nothing. */
export const minQueryLength = 2;

export type SearchGroup = { concept: string; entries: SearchEntry[] };

/**
 * The records matching `query`, grouped by concept in the server's order, once typing has paused.
 * A response to an older query is aborted: the generated query function passes the query's
 * `signal`, which TanStack Query aborts once its key is no longer observed.
 */
export function useSearchEverything(query: string, delay = 150) {
  const settled = useDebouncedValue(query.trim(), delay);
  const enabled = settled.length >= minQueryLength;
  const result = useQuery({
    ...getSearchOptions({ query: { q: settled } }),
    enabled,
    placeholderData: keepPreviousData,
  });
  const entries = enabled ? (result.data?.entries ?? []) : [];
  return {
    groups: groupByConcept(entries),
    searching: enabled && result.isFetching,
    failed: enabled && result.isError,
  };
}

export function groupByConcept(entries: SearchEntry[]): SearchGroup[] {
  const groups = new Map<string, SearchEntry[]>();
  for (const entry of entries) {
    const group = groups.get(entry.concept);
    if (group) group.push(entry);
    else groups.set(entry.concept, [entry]);
  }
  return [...groups].map(([concept, entries]) => ({ concept, entries }));
}
