import { getPlacementsOptions } from "@/api/@tanstack/react-query.gen";
import type { PlacementResponse, PlacementSort, PlacementStatusDto } from "@/api/types.gen";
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
import { amount, day, percent, statusLabels, statusVariants } from "./labels";
import { UpdatePlacementDialog } from "./update-placement-dialog";

export type PlacementFilters = {
  status?: PlacementStatusDto;
  clientId?: string;
  from?: string;
  to?: string;
};

const column = createDataTableColumnHelper<PlacementResponse>();
const columns = column.columns([
  column.accessor("placedOn", {
    header: "Placed",
    enableHiding: false,
    cell: (info) => day(info.getValue()),
  }),
  column.accessor("candidateName", {
    header: "Candidate",
    cell: (info) => (
      <RecordLink kind="candidate" id={info.row.original.candidateId} name={info.getValue()} />
    ),
  }),
  column.accessor("jobTitle", {
    header: "Job",
    enableSorting: false,
    cell: (info) => <RecordLink kind="job" id={info.row.original.jobId} name={info.getValue()} />,
  }),
  column.accessor("clientName", {
    header: "Client",
    cell: (info) => (
      <RecordLink kind="client" id={info.row.original.clientId} name={info.getValue()} />
    ),
  }),
  column.accessor("salary", {
    header: "Salary",
    cell: (info) => amount(info.getValue()),
  }),
  column.accessor("fee", {
    header: "Fee",
    cell: (info) => (
      <span>
        {amount(info.getValue())}{" "}
        <span className="text-muted-foreground">({percent(info.row.original.feeBasisPoints)})</span>
      </span>
    ),
  }),
  column.accessor("guaranteeEndsOn", {
    header: "Guarantee ends",
    enableSorting: false,
    cell: (info) => {
      const ends = info.getValue();
      return ends ? day(ends) : <span className="text-muted-foreground">No start date</span>;
    },
  }),
  column.accessor("status", {
    header: "Status",
    enableSorting: false,
    cell: (info) => (
      <Badge variant={statusVariants[info.getValue()]}>{statusLabels[info.getValue()]}</Badge>
    ),
  }),
  column.display({
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    enableHiding: false,
    cell: (info) => (
      <div className="flex justify-end">
        <UpdatePlacementDialog placement={info.row.original} />
      </div>
    ),
  }),
]);

export const placementSortKeys: readonly SortKey<PlacementSort>[] = [
  "placedOn",
  "candidateName",
  "clientName",
  "salary",
  "fee",
];

export function PlacementsTable({
  page,
  sort,
  filters,
  onChange,
}: ListPosition<PlacementSort> & {
  filters: PlacementFilters;
  onChange: (position: ListPosition<PlacementSort>) => void;
}) {
  const params = useListParams<PlacementSort>({
    page,
    sort,
    onChange,
    sortable: placementSortKeys,
  });
  const placements = useQuery({
    ...getPlacementsOptions({ query: { ...params.query, ...filters } }),
    placeholderData: keepPreviousData,
  });
  const table = useDataTable({
    columns,
    result: placements.data,
    params,
    getRowId: (placement) => placement.id,
  });

  return (
    <section className="space-y-3" aria-label="Placements">
      <div className="flex justify-end">
        <DataTableViewOptions table={table} />
      </div>
      {placements.isError ? (
        <p role="alert" className="text-destructive">
          {isUnavailable(placements.error)
            ? "Placements are still catching up with candidates, jobs and clients. Try again in a moment."
            : "Failed to load placements."}
        </p>
      ) : (
        <DataTable
          table={table}
          isLoading={placements.isPending}
          empty="No placements match. A placement is made when the pipeline moves a candidate to Placed."
        />
      )}
      <DataTablePagination table={table} />
    </section>
  );
}
