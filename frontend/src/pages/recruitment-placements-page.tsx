import { listSearch } from "@/components/data-table";
import { Page } from "@/components/page";
import {
  type PlacementFilters,
  PlacementFiltersBar,
  PlacementsTable,
  RevenueSummary,
} from "@/features/placements";
import { getRouteApi } from "@tanstack/react-router";
import { useCallback } from "react";

const route = getRouteApi("/app/recruitment/placements");

export function RecruitmentPlacementsPage() {
  const { page = 1, sort, status, clientId, from, to } = route.useSearch();
  const navigate = route.useNavigate();
  const filters: PlacementFilters = { status, clientId, from, to };

  const onFilters = useCallback(
    (next: PlacementFilters) =>
      navigate({ search: (prev) => ({ ...prev, ...next, page: undefined }) }),
    [navigate],
  );

  return (
    <Page
      title="Placements"
      description="Candidates placed with clients, the fee each earns, its guarantee, and the revenue they add up to."
    >
      <RevenueSummary from={from} to={to} />
      <PlacementFiltersBar filters={filters} onChange={onFilters} />
      <PlacementsTable
        page={page}
        sort={sort}
        filters={filters}
        onChange={(position) =>
          navigate({ search: (prev) => ({ ...prev, ...listSearch(position) }) })
        }
      />
    </Page>
  );
}
