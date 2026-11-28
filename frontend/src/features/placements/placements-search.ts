import type { PlacementSort } from "@/api/types.gen";
import { type ListSearch, validateListSearch } from "@/components/data-table";
import { statusLabels } from "./labels";
import { type PlacementFilters, placementSortKeys } from "./placements-table";

export type PlacementsSearch = ListSearch<PlacementSort> & PlacementFilters;

const isDate = (v: unknown): v is string => typeof v === "string" && /^\d{4}-\d{2}-\d{2}$/.test(v);

/** The placements page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validatePlacementsSearch(search: Record<string, unknown>): PlacementsSearch {
  return {
    ...validateListSearch<PlacementSort>(search, placementSortKeys),
    status:
      typeof search.status === "string" && search.status in statusLabels
        ? (search.status as PlacementFilters["status"])
        : undefined,
    clientId: typeof search.clientId === "string" && search.clientId ? search.clientId : undefined,
    from: isDate(search.from) ? search.from : undefined,
    to: isDate(search.to) ? search.to : undefined,
  };
}
