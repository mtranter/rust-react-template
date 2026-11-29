import type { JobSort } from "@/api/types.gen";
import {
  type ListSearch,
  searchOneOf,
  searchText,
  validateListSearch,
} from "@/components/data-table";
import { type JobFilters, jobSortKeys } from "./jobs-table";
import { statusLabels } from "./labels";

export type JobsSearch = ListSearch<JobSort> & JobFilters;

/** The jobs page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validateJobsSearch(search: Record<string, unknown>): JobsSearch {
  return {
    ...validateListSearch<JobSort>(search, jobSortKeys),
    clientId: searchText(search.clientId),
    skill: searchText(search.skill),
    status: searchOneOf(search.status, statusLabels),
  };
}
