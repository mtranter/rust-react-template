import { listSearch } from "@/components/data-table";
import { Page } from "@/components/page";
import {
  type InterviewFilters,
  InterviewFiltersBar,
  InterviewsTable,
  ScheduleInterviewDialog,
} from "@/features/interviews";
import { getRouteApi } from "@tanstack/react-router";
import { useCallback } from "react";

const route = getRouteApi("/app/recruitment/interviews");

export function RecruitmentInterviewsPage() {
  const { page = 1, sort, status, applicationId } = route.useSearch();
  const navigate = route.useNavigate();
  const filters: InterviewFilters = { status, applicationId };

  const onFilters = useCallback(
    (next: InterviewFilters) =>
      navigate({ search: (prev) => ({ ...prev, ...next, page: undefined }) }),
    [navigate],
  );

  return (
    <Page
      title="Interviews"
      description="Interviews scheduled for candidates in the pipeline, and how they went."
      actions={<ScheduleInterviewDialog applicationId={applicationId} />}
    >
      <InterviewFiltersBar filters={filters} onChange={onFilters} />
      <InterviewsTable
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
