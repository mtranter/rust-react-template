import type { CandidateSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import type { CandidateFilters } from "./candidates-table";
import { candidateSortKeys } from "./candidates-table";
import { remoteLabels, seniorityLabels, statusLabels } from "./labels";

export type CandidatesSearch = ListSearch<CandidateSort> & CandidateFilters;

function oneOf<T extends string>(value: unknown, options: Record<T, string>): T | undefined {
  return typeof value === "string" && value in options ? (value as T) : undefined;
}

function text(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value : undefined;
}

/** The candidates page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validateCandidatesSearch(search: Record<string, unknown>): CandidatesSearch {
  return {
    ...validateListSearch<CandidateSort>(search, candidateSortKeys),
    q: text(search.q),
    skill: text(search.skill),
    status: oneOf(search.status, statusLabels),
    seniority: oneOf(search.seniority, seniorityLabels),
    remotePreference: oneOf(search.remotePreference, remoteLabels),
  };
}
