import { getClientsOptions } from "@/api/@tanstack/react-query.gen";
import type { PlacementStatusDto } from "@/api/types.gen";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { useQuery } from "@tanstack/react-query";
import { statusLabels } from "./labels";
import type { PlacementFilters } from "./placements-table";

export function PlacementFiltersBar({
  filters,
  onChange,
}: {
  filters: PlacementFilters;
  onChange: (filters: PlacementFilters) => void;
}) {
  const clients = useQuery(getClientsOptions({ query: { limit: 100, sort: ["name"] } }));
  return (
    <search className="grid gap-3 sm:grid-cols-4" aria-label="Filter placements">
      <Field>
        <FieldLabel htmlFor="placements-client">Client</FieldLabel>
        <NativeSelect
          id="placements-client"
          className="w-full"
          value={filters.clientId ?? ""}
          onChange={(e) => onChange({ ...filters, clientId: e.target.value || undefined })}
        >
          <NativeSelectOption value="">Any</NativeSelectOption>
          {clients.data?.items.map((c) => (
            <NativeSelectOption key={c.id} value={c.id}>
              {c.name}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </Field>
      <Field>
        <FieldLabel htmlFor="placements-status">Status</FieldLabel>
        <NativeSelect
          id="placements-status"
          className="w-full"
          value={filters.status ?? ""}
          onChange={(e) =>
            onChange({ ...filters, status: (e.target.value || undefined) as PlacementStatusDto })
          }
        >
          <NativeSelectOption value="">Any</NativeSelectOption>
          {(Object.entries(statusLabels) as [PlacementStatusDto, string][]).map(([v, label]) => (
            <NativeSelectOption key={v} value={v}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </Field>
      <Field>
        <FieldLabel htmlFor="placements-from">Placed from</FieldLabel>
        <Input
          id="placements-from"
          type="date"
          value={filters.from ?? ""}
          onChange={(e) => onChange({ ...filters, from: e.target.value || undefined })}
        />
      </Field>
      <Field>
        <FieldLabel htmlFor="placements-to">Placed to</FieldLabel>
        <Input
          id="placements-to"
          type="date"
          value={filters.to ?? ""}
          onChange={(e) => onChange({ ...filters, to: e.target.value || undefined })}
        />
      </Field>
    </search>
  );
}
