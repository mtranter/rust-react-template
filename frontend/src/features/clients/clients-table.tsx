import { getClientsOptions } from "@/api/@tanstack/react-query.gen";
import type { ClientResponse, ClientSort } from "@/api/types.gen";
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
import { EditClientDialog } from "./client-dialogs";
import { statusLabels } from "./client-form";

const statusVariant = { prospect: "info", active: "success", dormant: "secondary" } as const;

const column = createDataTableColumnHelper<ClientResponse>();
const columns = column.columns([
  column.accessor("name", {
    header: "Client",
    enableHiding: false,
    cell: (info) => (
      <Link
        to="/recruitment/clients/$client"
        params={{ client: info.row.original.id }}
        className="font-medium hover:underline"
      >
        {info.getValue()}
      </Link>
    ),
  }),
  column.accessor("status", {
    header: "Status",
    enableSorting: false,
    cell: (info) => (
      <Badge variant={statusVariant[info.getValue()]}>{statusLabels[info.getValue()]}</Badge>
    ),
  }),
  column.accessor("industry", { header: "Industry", enableSorting: false }),
  column.accessor("feeBasisPoints", {
    header: "Fee",
    cell: (info) => `${info.getValue() / 100}%`,
  }),
  column.accessor("contacts", {
    header: "Contacts",
    enableSorting: false,
    cell: (info) =>
      info
        .getValue()
        .map((c) => (c.title ? `${c.name} (${c.title})` : c.name))
        .join(", "),
  }),
  column.accessor("owner", { header: "Owner", enableSorting: false }),
  column.accessor("createdAt", {
    header: "Added",
    cell: (info) =>
      new Date(info.getValue()).toLocaleDateString(undefined, { dateStyle: "medium" }),
  }),
  column.display({
    id: "actions",
    header: () => <span className="sr-only">Actions</span>,
    enableHiding: false,
    cell: (info) => <EditClientDialog client={info.row.original} />,
  }),
]);

export const clientSortKeys: readonly SortKey<ClientSort>[] = [
  "name",
  "feeBasisPoints",
  "createdAt",
];

export function ClientsTable({
  page,
  sort,
  onChange,
}: ListPosition<ClientSort> & { onChange: (position: ListPosition<ClientSort>) => void }) {
  const params = useListParams<ClientSort>({ page, sort, onChange, sortable: clientSortKeys });
  const clients = useQuery({
    ...getClientsOptions({ query: params.query }),
    placeholderData: keepPreviousData,
  });
  const table = useDataTable({
    columns,
    result: clients.data,
    params,
    getRowId: (client) => client.id,
    hidden: ["owner"],
  });

  return (
    <section className="space-y-3" aria-label="Clients">
      <div className="flex justify-end">
        <DataTableViewOptions table={table} />
      </div>
      {clients.isError ? (
        <p role="alert" className="text-destructive">
          Failed to load clients.
        </p>
      ) : (
        <DataTable table={table} isLoading={clients.isPending} empty="No clients yet." />
      )}
      <DataTablePagination table={table} />
    </section>
  );
}
