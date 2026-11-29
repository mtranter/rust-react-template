import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { useDebouncedInput } from "@/hooks/use-debounced-input";
import type { CandidateFilters } from "./candidates-table";
import { remoteLabels, seniorityLabels, statusLabels } from "./labels";

export function CandidateFiltersBar({
  filters,
  onChange,
}: {
  filters: CandidateFilters;
  onChange: (filters: CandidateFilters) => void;
}) {
  const set = (changes: Partial<CandidateFilters>) => onChange({ ...filters, ...changes });
  const [q, setQ] = useDebouncedInput(filters.q ?? "", (v) => set({ q: v || undefined }));
  const [skill, setSkill] = useDebouncedInput(filters.skill ?? "", (v) =>
    set({ skill: v || undefined }),
  );

  const select = <T extends string>(
    id: string,
    label: string,
    value: T | undefined,
    options: Record<T, string>,
    onPick: (value: T | undefined) => void,
  ) => (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <NativeSelect
        id={id}
        className="w-full"
        value={value ?? ""}
        onChange={(e) => onPick((e.target.value || undefined) as T | undefined)}
      >
        <NativeSelectOption value="">Any</NativeSelectOption>
        {(Object.entries(options) as [T, string][]).map(([v, text]) => (
          <NativeSelectOption key={v} value={v}>
            {text}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </Field>
  );

  return (
    <search className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5" aria-label="Filter candidates">
      <Field>
        <FieldLabel htmlFor="candidates-q">Search</FieldLabel>
        <Input
          id="candidates-q"
          type="search"
          placeholder="Name, email or location"
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
      </Field>
      <Field>
        <FieldLabel htmlFor="candidates-skill">Skill</FieldLabel>
        <Input
          id="candidates-skill"
          placeholder="e.g. Rust"
          value={skill}
          onChange={(e) => setSkill(e.target.value)}
        />
      </Field>
      {select("candidates-status", "Status", filters.status, statusLabels, (status) =>
        set({ status }),
      )}
      {select(
        "candidates-seniority",
        "Seniority",
        filters.seniority,
        seniorityLabels,
        (seniority) => set({ seniority }),
      )}
      {select(
        "candidates-remote",
        "Remote preference",
        filters.remotePreference,
        remoteLabels,
        (remotePreference) => set({ remotePreference }),
      )}
    </search>
  );
}
