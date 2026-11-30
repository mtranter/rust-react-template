import type { NoteSummarySort } from "@/api/types.gen";
import { type ListSearch, searchText, validateListSearch } from "@/components/data-table";
import { noteSummarySortKeys } from "./note-search";

export function validateNoteSearchSearch(
  search: Record<string, unknown>,
): { q?: string } & ListSearch<NoteSummarySort> {
  return {
    q: searchText(search.q),
    ...validateListSearch<NoteSummarySort>(search, noteSummarySortKeys),
  };
}
