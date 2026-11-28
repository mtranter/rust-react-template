import { getClientsOptions } from "@/api/@tanstack/react-query.gen";
import type { JobRequest, JobResponse, JobStatusDto, WorkplaceDto } from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import { FixedField } from "@/components/fixed-field";
import { Button } from "@/components/ui/button";
import { DialogClose, DialogFooter } from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { useQuery } from "@tanstack/react-query";
import { statusLabels, workplaceLabels } from "./labels";

export const formFields = [
  "clientId",
  "title",
  "description",
  "requiredSkills",
  "salaryMin",
  "salaryMax",
  "location",
  "workplace",
  "status",
] as const;

export type JobValues = {
  clientId: string;
  title: string;
  description: string;
  /** Comma-separated, as the user types them. */
  requiredSkills: string;
  salaryMin: string;
  salaryMax: string;
  location: string;
  workplace: WorkplaceDto;
  status: JobStatusDto;
};

export function valuesOf(job?: JobResponse, clientId?: string): JobValues {
  return {
    clientId: job?.clientId ?? clientId ?? "",
    title: job?.title ?? "",
    description: job?.description ?? "",
    requiredSkills: (job?.requiredSkills ?? []).join(", "),
    salaryMin: job?.salaryMin != null ? String(job.salaryMin) : "",
    salaryMax: job?.salaryMax != null ? String(job.salaryMax) : "",
    location: job?.location ?? "",
    workplace: job?.workplace ?? "onsite",
    status: job?.status ?? "open",
  };
}

/** A blank amount is no bound; anything unparseable is sent as `-1`, so the server names the field. */
function amount(raw: string): number | undefined {
  if (raw.trim() === "") return undefined;
  const n = Number(raw);
  return Number.isFinite(n) ? Math.round(n) : -1;
}

export function requestOf(v: JobValues): JobRequest {
  return {
    clientId: v.clientId,
    title: v.title,
    description: v.description,
    requiredSkills: v.requiredSkills.split(","),
    salaryMin: amount(v.salaryMin),
    salaryMax: amount(v.salaryMax),
    location: v.location,
    workplace: v.workplace,
    status: v.status,
  };
}

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

/** Clients to pick from: the first hundred by name, which an agency's book fits in. */
function useClientChoices(enabled: boolean) {
  return useQuery({ ...getClientsOptions({ query: { limit: 100, sort: ["name"] } }), enabled });
}

/** A requisition's whole details, for opening one or editing one in a dialog. */
export function JobForm({
  initial,
  save,
  submitLabel,
  changedMeanwhile,
  fixedClient,
  onSaved,
}: {
  initial: JobValues;
  /** The client's name when opened from its page: the client is shown, not chosen. */
  fixedClient?: string;
  save: (body: JobRequest) => Promise<unknown>;
  submitLabel: string;
  changedMeanwhile?: boolean;
  onSaved: () => void;
}) {
  const clients = useClientChoices(!fixedClient);
  const form = useForm({
    defaultValues: initial,
    validators: {
      onSubmitAsync: async ({ value }) => {
        try {
          await save(requestOf(value));
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: onSaved,
  });

  const text = (
    name: "title" | "location" | "requiredSkills" | "salaryMin" | "salaryMax",
    label: string,
    props: React.ComponentProps<typeof Input> = {},
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`job-${name}`}>{label}</FieldLabel>
          <Input
            id={`job-${name}`}
            autoComplete="off"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
            aria-invalid={field.state.meta.errors.length > 0}
            aria-describedby={`job-${name}-error`}
            {...props}
          />
          <FieldError id={`job-${name}-error`} errors={errorsOf(field.state.meta.errors)} />
        </Field>
      )}
    </form.Field>
  );

  const select = <T extends string>(
    name: "workplace" | "status",
    label: string,
    options: Record<T, string>,
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field>
          <FieldLabel htmlFor={`job-${name}`}>{label}</FieldLabel>
          <NativeSelect
            id={`job-${name}`}
            className="w-full"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value as never)}
          >
            {(Object.entries(options) as [T, string][]).map(([value, text]) => (
              <NativeSelectOption key={value} value={value}>
                {text}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </Field>
      )}
    </form.Field>
  );

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        form.handleSubmit();
      }}
      className="grid gap-4"
    >
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="job" />}
      {fixedClient ? (
        <FixedField id="job-clientId" label="Client" value={fixedClient} />
      ) : (
        <form.Field name="clientId">
          {(field) => (
            <Field data-invalid={field.state.meta.errors.length > 0}>
              <FieldLabel htmlFor="job-clientId">Client</FieldLabel>
              <NativeSelect
                id="job-clientId"
                className="w-full"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.target.value)}
                aria-invalid={field.state.meta.errors.length > 0}
                aria-describedby="job-clientId-error"
              >
                <NativeSelectOption value="">
                  {clients.isPending ? "Loading clients…" : "Choose a client"}
                </NativeSelectOption>
                {clients.data?.items.map((c) => (
                  <NativeSelectOption key={c.id} value={c.id}>
                    {c.name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
              <FieldError id="job-clientId-error" errors={errorsOf(field.state.meta.errors)} />
            </Field>
          )}
        </form.Field>
      )}
      {text("title", "Job title")}
      {text("requiredSkills", "Required skills", { placeholder: "Rust, Postgres, AWS" })}
      <div className="grid gap-4 sm:grid-cols-2">
        {text("salaryMin", "Salary from (yearly)", { inputMode: "numeric", type: "number" })}
        {text("salaryMax", "Salary to (yearly)", { inputMode: "numeric", type: "number" })}
        {text("location", "Location")}
        {select("workplace", "Workplace", workplaceLabels)}
        {select("status", "Status", statusLabels)}
      </div>
      <form.Field name="description">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="job-description">Description</FieldLabel>
            <Textarea
              id="job-description"
              rows={4}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-describedby="job-description-error"
            />
            <FieldError id="job-description-error" errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe
          selector={(state) =>
            [state.isSubmitting, state.values.title, state.values.clientId] as const
          }
        >
          {([isSubmitting, title, clientId]) => (
            <Button type="submit" disabled={isSubmitting || !title || !clientId}>
              {submitLabel}
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}
