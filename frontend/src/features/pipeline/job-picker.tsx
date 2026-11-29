import { getJobsOptions } from "@/api/@tanstack/react-query.gen";
import { Field, FieldLabel } from "@/components/ui/field";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { useQuery } from "@tanstack/react-query";

/** The job filter, picked from the first 100 open-or-not jobs by title. */
export function JobPicker({
  jobId,
  onChange,
}: {
  jobId?: string;
  onChange: (jobId: string | undefined) => void;
}) {
  const jobs = useQuery(getJobsOptions({ query: { limit: 100, sort: ["title"] } }));
  return (
    <Field className="max-w-sm">
      <FieldLabel htmlFor="pipeline-job">Job</FieldLabel>
      <NativeSelect
        id="pipeline-job"
        className="w-full"
        value={jobId ?? ""}
        onChange={(e) => onChange(e.target.value || undefined)}
      >
        <NativeSelectOption value="">All jobs</NativeSelectOption>
        {jobs.data?.items.map((j) => (
          <NativeSelectOption key={j.id} value={j.id}>
            {j.clientName ? `${j.title} (${j.clientName})` : j.title}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </Field>
  );
}
