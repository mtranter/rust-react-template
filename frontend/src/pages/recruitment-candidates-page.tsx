import { listSearch } from "@/components/data-table";
import { Page } from "@/components/page";
import {
  type CandidateFilters,
  CandidateFiltersBar,
  CandidatesTable,
  NewCandidateDialog,
} from "@/features/candidates";
import { getRouteApi } from "@tanstack/react-router";
import { useCallback } from "react";

const route = getRouteApi("/app/recruitment/candidates");

export function RecruitmentCandidatesPage() {
  const { page = 1, sort, q, skill, status, seniority, remotePreference } = route.useSearch();
  const navigate = route.useNavigate();
  const filters: CandidateFilters = { q, skill, status, seniority, remotePreference };

  const onFilters = useCallback(
    (next: CandidateFilters) =>
      navigate({ search: (prev) => ({ ...prev, ...next, page: undefined }) }),
    [navigate],
  );

  return (
    <Page
      title="Candidates"
      description="The talent pool: who is looking, what they do and what they expect."
      actions={<NewCandidateDialog />}
    >
      <CandidateFiltersBar filters={filters} onChange={onFilters} />
      <CandidatesTable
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
