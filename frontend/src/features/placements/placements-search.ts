import type { PlacementSort } from "@/api/types.gen";
import {
  type ListSearch,
  searchDay,
  searchOneOf,
  searchText,
  validateListSearch,
} from "@/components/data-table";
import { statusLabels } from "./labels";
import { type PlacementFilters, placementSortKeys } from "./placements-table";

export type PlacementsSearch = ListSearch<PlacementSort> & PlacementFilters;

/** The placements page's search, each unknown value `undefined` (see `validateListSearch`). */
export function validatePlacementsSearch(search: Record<string, unknown>): PlacementsSearch {
  return {
    ...validateListSearch<PlacementSort>(search, placementSortKeys),
    status: searchOneOf(search.status, statusLabels),
    clientId: searchText(search.clientId),
    from: searchDay(search.from),
    to: searchDay(search.to),
  };
}
