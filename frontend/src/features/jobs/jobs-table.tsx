import { getJobsOptions } from "@/api/@tanstack/react-query.gen";
import type { JobResponse, JobSort, JobStatusDto } from "@/api/types.gen";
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
import { Badge } from "@/components/ui/badge";
import { isUnavailable } from "@/lib/api-errors";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { EditJobDialog } from "./job-dialogs";
import { salaryBand, statusLabels, statusVariants, workplaceLabels } from "./labels";

export type JobFilters = {
  clientId?: string;
  status?: JobStatusDto;
  skill?: string;
};

const column = createDataTableColumnHelper<JobResponse>();
const columns = column.columns([
  column.accessor("title", {
    header: "Job",
    enableHiding: false,
    cell: (info) => (
      <Link
        to="/recruitment/jobs/$job"
        params={{ job: info.row.original.id }}
        className="font-medium hover:underline"
      >
        {info.getValue()}
      </Link>
    ),
  }),
  column.accessor("clientName", {
    header: "Client",
    cell: (info) => (
      <Link
        to="/recruitment/clients/$client"
        params={{ client: info.row.original.clientId }}
        className="hover:underline"
      >
        {info.getValue() ?? "Unknown"}
      </Link>
    ),
  }),
  column.accessor("status", {
    header: "Status",
    cell: (info) => (
      <Badge variant={statusVariants[info.getValue()]}>{statusLabels[info.getValue()]}</Badge>
    ),
  }),
  column.accessor("requiredSkills", {
    header: "Skills",
    enableSorting: false,
    cell: (info) => (
      <div className="flex flex-wrap gap-1">
        {info.getValue().map((skill) => (
          <Badge key={skill} variant="outline">
            {skill}
          </Badge>
        ))}
      </div>
    ),
  }),
  column.display({
    id: "salary",
    header: "Salary",
    cell: (info) => salaryBand(info.row.original.salaryMin, info.row.original.salaryMax),
  }),
  column.display({
    id: "where",
    header: "Location",
    cell: (info) => {
      const { location, workplace } = info.row.original;
      return [location, workplaceLabels[workplace]].filter(Boolean).join(" · ");
    },
  }),
  column.accessor("createdAt", {
    header: "Opened",
    cell: (info) =>
      new Date(info.getValue()).toLocaleDateString(undefined, { dateStyle: "medium" }),
  }),
  column.display({
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    enableHiding: false,
    cell: (info) => <EditJobDialog job={info.row.original} />,
  }),
]);

export const jobSortKeys: readonly SortKey<JobSort>[] = [
  "title",
  "clientName",
  "status",
  "createdAt",
];

export function JobsTable({
  page,
  sort,
  filters,
  onChange,
}: ListPosition<JobSort> & {
  filters: JobFilters;
  onChange: (position: ListPosition<JobSort>) => void;
}) {
  const params = useListParams<JobSort>({ page, sort, onChange, sortable: jobSortKeys });
  const jobs = useQuery({
    ...getJobsOptions({ query: { ...params.query, ...filters } }),
    placeholderData: keepPreviousData,
  });
  const table = useDataTable({
    columns,
    result: jobs.data,
    params,
    getRowId: (job) => job.id,
  });

  return (
    <section className="space-y-3" aria-label="Jobs">
      <div className="flex justify-end">
        <DataTableViewOptions table={table} />
      </div>
      {jobs.isError ? (
        <p role="alert" className="text-destructive">
          {isUnavailable(jobs.error)
            ? "Jobs are still catching up with clients. Try again in a moment."
            : "Failed to load jobs."}
        </p>
      ) : (
        <DataTable table={table} isLoading={jobs.isPending} empty="No jobs match." />
      )}
      <DataTablePagination table={table} />
    </section>
  );
}
