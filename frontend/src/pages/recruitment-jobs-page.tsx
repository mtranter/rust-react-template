import { listSearch } from "@/components/data-table";
import { Page } from "@/components/page";
import { type JobFilters, JobFiltersBar, JobsTable, NewJobDialog } from "@/features/jobs";
import { getRouteApi } from "@tanstack/react-router";
import { useCallback } from "react";

const route = getRouteApi("/app/recruitment/jobs");

export function RecruitmentJobsPage() {
  const { page = 1, sort, clientId, status, skill } = route.useSearch();
  const navigate = route.useNavigate();
  const filters: JobFilters = { clientId, status, skill };

  const onFilters = useCallback(
    (next: JobFilters) => navigate({ search: (prev) => ({ ...prev, ...next, page: undefined }) }),
    [navigate],
  );

  return (
    <Page
      title="Jobs"
      description="Open requisitions: the roles your clients are hiring for."
      actions={<NewJobDialog />}
    >
      <JobFiltersBar filters={filters} onChange={onFilters} />
      <JobsTable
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
