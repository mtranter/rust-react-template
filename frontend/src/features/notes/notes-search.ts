import type { NoteSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import { noteSortKeys } from "./notes-table";

export function validateNotesSearch(search: Record<string, unknown>): ListSearch<NoteSort> {
  return validateListSearch<NoteSort>(search, noteSortKeys);
}
