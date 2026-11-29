import { getClientsOptions } from "@/api/@tanstack/react-query.gen";
import type { JobStatusDto } from "@/api/types.gen";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { useDebouncedInput } from "@/hooks/use-debounced-input";
import { useQuery } from "@tanstack/react-query";
import type { JobFilters } from "./jobs-table";
import { statusLabels } from "./labels";

export function JobFiltersBar({
  filters,
  onChange,
}: {
  filters: JobFilters;
  onChange: (filters: JobFilters) => void;
}) {
  const clients = useQuery(getClientsOptions({ query: { limit: 100, sort: ["name"] } }));
  const [skill, setSkill] = useDebouncedInput(filters.skill ?? "", (v) =>
    onChange({ ...filters, skill: v || undefined }),
  );

  return (
    <search className="grid gap-3 sm:grid-cols-3" aria-label="Filter jobs">
      <Field>
        <FieldLabel htmlFor="jobs-client">Client</FieldLabel>
        <NativeSelect
          id="jobs-client"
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
        <FieldLabel htmlFor="jobs-status">Status</FieldLabel>
        <NativeSelect
          id="jobs-status"
          className="w-full"
          value={filters.status ?? ""}
          onChange={(e) =>
            onChange({ ...filters, status: (e.target.value || undefined) as JobStatusDto })
          }
        >
          <NativeSelectOption value="">Any</NativeSelectOption>
          {(Object.entries(statusLabels) as [JobStatusDto, string][]).map(([v, label]) => (
            <NativeSelectOption key={v} value={v}>
              {label}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      </Field>
      <Field>
        <FieldLabel htmlFor="jobs-skill">Skill</FieldLabel>
        <Input
          id="jobs-skill"
          placeholder="e.g. Rust"
          value={skill}
          onChange={(e) => setSkill(e.target.value)}
        />
      </Field>
    </search>
  );
}
