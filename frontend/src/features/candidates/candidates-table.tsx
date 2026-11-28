import { getCandidatesOptions } from "@/api/@tanstack/react-query.gen";
import type {
  CandidateResponse,
  CandidateSort,
  CandidateStatus,
  RemotePreference,
  Seniority,
} from "@/api/types.gen";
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
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { EditCandidateDialog } from "./candidate-dialogs";
import { remoteLabels, salaryText, seniorityLabels, statusLabels, statusVariants } from "./labels";

const column = createDataTableColumnHelper<CandidateResponse>();
const columns = column.columns([
  column.accessor("name", {
    header: "Name",
    enableHiding: false,
    cell: (info) => (
      <div>
        <Link
          to="/recruitment/candidates/$candidate"
          params={{ candidate: info.row.original.id }}
          className="font-medium hover:underline"
        >
          {info.getValue()}
        </Link>
        {info.row.original.email && (
          <div className="text-xs text-muted-foreground">{info.row.original.email}</div>
        )}
      </div>
    ),
  }),
  column.accessor("skills", {
    header: "Skills",
    enableSorting: false,
    cell: (info) => (
      <div className="flex flex-wrap gap-1">
        {info.getValue().map((skill) => (
          <Badge key={skill} variant="secondary">
            {skill}
          </Badge>
        ))}
      </div>
    ),
  }),
  column.accessor("seniority", {
    header: "Seniority",
    enableSorting: false,
    cell: (info) => seniorityLabels[info.getValue()],
  }),
  column.accessor("location", { header: "Location", enableSorting: false }),
  column.accessor("remotePreference", {
    header: "Remote",
    enableSorting: false,
    cell: (info) => remoteLabels[info.getValue()],
  }),
  column.accessor("salaryExpectation", {
    header: "Salary expectation",
    cell: (info) => salaryText(info.getValue()),
  }),
  column.accessor("status", {
    header: "Status",
    enableSorting: false,
    cell: (info) => (
      <Badge variant={statusVariants[info.getValue()]}>{statusLabels[info.getValue()]}</Badge>
    ),
  }),
  column.accessor("createdAt", {
    header: "Added",
    cell: (info) =>
      new Date(info.getValue()).toLocaleDateString(undefined, { dateStyle: "medium" }),
  }),
  column.display({
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    enableHiding: false,
    cell: (info) => <EditCandidateDialog candidate={info.row.original} />,
  }),
]);

export const candidateSortKeys: readonly SortKey<CandidateSort>[] = [
  "name",
  "createdAt",
  "salaryExpectation",
];

/** What narrows the talent pool, as the API takes it. */
export type CandidateFilters = {
  q?: string;
  skill?: string;
  status?: CandidateStatus;
  seniority?: Seniority;
  remotePreference?: RemotePreference;
};

export function CandidatesTable({
  page,
  sort,
  filters,
  onChange,
}: ListPosition<CandidateSort> & {
  filters: CandidateFilters;
  onChange: (position: ListPosition<CandidateSort>) => void;
}) {
  const params = useListParams<CandidateSort>({
    page,
    sort,
    onChange,
    sortable: candidateSortKeys,
  });
  const candidates = useQuery({
    ...getCandidatesOptions({ query: { ...params.query, ...filters } }),
    placeholderData: keepPreviousData,
  });
  const table = useDataTable({
    columns,
    result: candidates.data,
    params,
    getRowId: (candidate) => candidate.id,
    hidden: ["createdAt"],
  });

  return (
    <section className="space-y-3" aria-label="Candidates">
      <div className="flex justify-end">
        <DataTableViewOptions table={table} />
      </div>
      {candidates.isError ? (
        <p role="alert" className="text-destructive">
          Failed to load candidates.
        </p>
      ) : (
        <DataTable table={table} isLoading={candidates.isPending} empty="No candidates match." />
      )}
      <DataTablePagination table={table} />
    </section>
  );
}
