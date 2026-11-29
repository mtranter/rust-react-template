import type { CandidateSort } from "@/api/types.gen";
import {
  type ListSearch,
  searchOneOf,
  searchText,
  validateListSearch,
} from "@/components/data-table";
import type { CandidateFilters } from "./candidates-table";
import { candidateSortKeys } from "./candidates-table";
import { remoteLabels, seniorityLabels, statusLabels } from "./labels";

export type CandidatesSearch = ListSearch<CandidateSort> & CandidateFilters;

/** The candidates page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validateCandidatesSearch(search: Record<string, unknown>): CandidatesSearch {
  return {
    ...validateListSearch<CandidateSort>(search, candidateSortKeys),
    q: searchText(search.q),
    skill: searchText(search.skill),
    status: searchOneOf(search.status, statusLabels),
    seniority: searchOneOf(search.seniority, seniorityLabels),
    remotePreference: searchOneOf(search.remotePreference, remoteLabels),
  };
}
