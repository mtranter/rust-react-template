import type { InterviewStatusDto } from "@/api/types.gen";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { InterviewFilters } from "./interviews-table";
import { statusLabels } from "./labels";

export function InterviewFiltersBar({
  filters,
  onChange,
}: {
  filters: InterviewFilters;
  onChange: (next: InterviewFilters) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <NativeSelect
        aria-label="Status"
        value={filters.status ?? ""}
        onChange={(e) =>
          onChange({ ...filters, status: (e.target.value || undefined) as InterviewStatusDto })
        }
      >
        <NativeSelectOption value="">Any status</NativeSelectOption>
        {(Object.entries(statusLabels) as [InterviewStatusDto, string][]).map(([v, t]) => (
          <NativeSelectOption key={v} value={v}>
            {t}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </div>
  );
}
