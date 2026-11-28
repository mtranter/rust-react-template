import type { InterviewSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import { type InterviewFilters, interviewSortKeys } from "./interviews-table";
import { statusLabels } from "./labels";

export type InterviewsSearch = ListSearch<InterviewSort> & InterviewFilters;

/** The interviews page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validateInterviewsSearch(search: Record<string, unknown>): InterviewsSearch {
  return {
    ...validateListSearch<InterviewSort>(search, interviewSortKeys),
    status:
      typeof search.status === "string" && search.status in statusLabels
        ? (search.status as InterviewFilters["status"])
        : undefined,
    applicationId:
      typeof search.applicationId === "string" && search.applicationId
        ? search.applicationId
        : undefined,
  };
}
