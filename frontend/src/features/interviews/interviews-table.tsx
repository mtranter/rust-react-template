import { getInterviewsOptions } from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse, InterviewSort, InterviewStatusDto } from "@/api/types.gen";
import {
  DataTable,
  DataTablePagination,
  DataTableViewOptions,
  type ListPosition,
  type SortKey,
  createDataTableColumnHelper,
  useDataTable,
  useListParams,
} from "@/components/data-table";
import { RecordLink } from "@/components/record-link";
import { Badge } from "@/components/ui/badge";
import { isUnavailable } from "@/lib/api-errors";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { CancelInterviewButton } from "./cancel-interview-button";
import {
  kindLabels,
  outcomeLabels,
  outcomeVariants,
  statusLabels,
  statusVariants,
  when,
} from "./labels";
import { RecordOutcomeDialog } from "./record-outcome-dialog";
import { RescheduleInterviewDialog } from "./reschedule-interview-dialog";

export type InterviewFilters = {
  status?: InterviewStatusDto;
  applicationId?: string;
};

const column = createDataTableColumnHelper<InterviewResponse>();
const columns = column.columns([
  column.accessor("scheduledAt", {
    header: "When",
    enableHiding: false,
    cell: (info) => when(info.getValue()),
  }),
  column.accessor("candidateName", {
    header: "Candidate",
    cell: (info) => (
      <RecordLink kind="candidate" id={info.row.original.candidateId} name={info.getValue()} />
    ),
  }),
  column.accessor("jobTitle", {
    header: "Job",
    cell: (info) => <RecordLink kind="job" id={info.row.original.jobId} name={info.getValue()} />,
  }),
  column.accessor("kind", {
    header: "Kind",
    enableSorting: false,
    cell: (info) => kindLabels[info.getValue()],
  }),
  column.accessor("interviewers", {
    header: "Interviewers",
    enableSorting: false,
    cell: (info) => info.getValue().join(", "),
  }),
  column.accessor("status", {
    header: "Status",
    cell: (info) => {
      const { outcome } = info.row.original;
      return outcome ? (
        <Badge variant={outcomeVariants[outcome]}>{outcomeLabels[outcome]}</Badge>
      ) : (
        <Badge variant={statusVariants[info.getValue()]}>{statusLabels[info.getValue()]}</Badge>
      );
    },
  }),
  column.display({
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    enableHiding: false,
    cell: (info) => {
      const interview = info.row.original;
      return (
        <div className="flex justify-end">
          {interview.status === "scheduled" && <RescheduleInterviewDialog interview={interview} />}
          {interview.status !== "cancelled" && <RecordOutcomeDialog interview={interview} />}
          {interview.status === "scheduled" && <CancelInterviewButton interview={interview} />}
        </div>
      );
    },
  }),
]);

export const interviewSortKeys: readonly SortKey<InterviewSort>[] = [
  "scheduledAt",
  "candidateName",
  "jobTitle",
  "status",
];

export function InterviewsTable({
  page,
  sort,
  filters,
  onChange,
}: ListPosition<InterviewSort> & {
  filters: InterviewFilters;
  onChange: (position: ListPosition<InterviewSort>) => void;
}) {
  const params = useListParams<InterviewSort>({
    page,
    sort,
    onChange,
    sortable: interviewSortKeys,
  });
  const interviews = useQuery({
    ...getInterviewsOptions({ query: { ...params.query, ...filters } }),
    placeholderData: keepPreviousData,
  });
  const table = useDataTable({
    columns,
    result: interviews.data,
    params,
    getRowId: (interview) => interview.id,
  });

  return (
    <section className="space-y-3" aria-label="Interviews">
      <div className="flex justify-end">
        <DataTableViewOptions table={table} />
      </div>
      {interviews.isError ? (
        <p role="alert" className="text-destructive">
          {isUnavailable(interviews.error)
            ? "Interviews are still catching up with the pipeline. Try again in a moment."
            : "Failed to load interviews."}
        </p>
      ) : (
        <DataTable table={table} isLoading={interviews.isPending} empty="No interviews match." />
      )}
      <DataTablePagination table={table} />
    </section>
  );
}
