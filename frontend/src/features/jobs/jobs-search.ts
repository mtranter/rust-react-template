import type { JobSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import { type JobFilters, jobSortKeys } from "./jobs-table";
import { statusLabels } from "./labels";

export type JobsSearch = ListSearch<JobSort> & JobFilters;

function text(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value : undefined;
}

/** The jobs page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validateJobsSearch(search: Record<string, unknown>): JobsSearch {
  return {
    ...validateListSearch<JobSort>(search, jobSortKeys),
    clientId: text(search.clientId),
    skill: text(search.skill),
    status:
      typeof search.status === "string" && search.status in statusLabels
        ? (search.status as JobFilters["status"])
        : undefined,
  };
}
