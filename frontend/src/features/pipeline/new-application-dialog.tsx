import {
  getCandidatesOptions,
  getJobsOptions,
  getPipelineApplicationsQueryKey,
  postPipelineApplicationsMutation,
} from "@/api/@tanstack/react-query.gen";
import { FixedField } from "@/components/fixed-field";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { toast } from "@/components/ui/toast";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { PlusIcon } from "lucide-react";
import { useState } from "react";

const formFields = ["candidateId", "jobId"] as const;

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

/** Puts a candidate forward for a job, at `sourced`; `jobId` or `candidateId` preselects one. */
export function NewApplicationDialog({
  jobId,
  candidateId,
  fixedName,
  label = "Add candidate",
  variant = "default",
  size = "default",
}: {
  jobId?: string;
  candidateId?: string;
  /** The preselected candidate's or job's name, shown fixed: the screen opening it decided it. */
  fixedName?: string;
  label?: string;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
}) {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const candidates = useQuery({
    ...getCandidatesOptions({ query: { limit: 100, sort: ["name"] } }),
    enabled: open && !(candidateId && fixedName),
  });
  const jobs = useQuery({
    ...getJobsOptions({ query: { limit: 100, sort: ["title"] } }),
    enabled: open && !(jobId && fixedName),
  });
  const create = useMutation({
    ...postPipelineApplicationsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getPipelineApplicationsQueryKey() }),
  });
  const form = useForm({
    defaultValues: { candidateId: candidateId ?? "", jobId: jobId ?? "" },
    validators: {
      onSubmitAsync: async ({ value }) => {
        try {
          await create.mutateAsync({ body: value });
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Candidate added to the pipeline" });
      form.reset();
      setOpen(false);
    },
  });

  const picker = (
    name: (typeof formFields)[number],
    label: string,
    options: { id: string; label: string }[],
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`application-${name}`}>{label}</FieldLabel>
          <NativeSelect
            id={`application-${name}`}
            className="w-full"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
          >
            <NativeSelectOption value="">Choose…</NativeSelectOption>
            {options.map((o) => (
              <NativeSelectOption key={o.id} value={o.id}>
                {o.label}
              </NativeSelectOption>
            ))}
          </NativeSelect>
          <FieldError errors={errorsOf(field.state.meta.errors)} />
        </Field>
      )}
    </form.Field>
  );

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next) {
          form.setFieldValue("jobId", jobId ?? "");
          form.setFieldValue("candidateId", candidateId ?? "");
        }
      }}
    >
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> {label}
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Add a candidate to a job</DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            form.handleSubmit();
          }}
        >
          {candidateId && fixedName ? (
            <FixedField id="application-candidate" label="Candidate" value={fixedName} />
          ) : (
            picker(
              "candidateId",
              "Candidate",
              (candidates.data?.items ?? []).map((c) => ({ id: c.id, label: c.name })),
            )
          )}
          {jobId && fixedName ? (
            <FixedField id="application-job" label="Job" value={fixedName} />
          ) : (
            picker(
              "jobId",
              "Job",
              (jobs.data?.items ?? []).map((j) => ({
                id: j.id,
                label: j.clientName ? `${j.title} (${j.clientName})` : j.title,
              })),
            )
          )}
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <form.Subscribe
              selector={(s) => [s.isSubmitting, s.values.candidateId, s.values.jobId] as const}
            >
              {([submitting, candidate, job]) => (
                <Button type="submit" disabled={submitting || !candidate || !job}>
                  Add
                </Button>
              )}
            </form.Subscribe>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
