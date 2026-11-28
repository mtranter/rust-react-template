import { getPipelineApplicationsOptions } from "@/api/@tanstack/react-query.gen";
import type {
  ApplicationResponse,
  InterviewKindDto,
  InterviewResponse,
  ScheduleInterviewRequest,
} from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import { FixedField } from "@/components/fixed-field";
import { Button } from "@/components/ui/button";
import { DialogClose, DialogFooter } from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { useQuery } from "@tanstack/react-query";
import { fromLocalInput, kindLabels, localInput } from "./labels";

export const formFields = [
  "applicationId",
  "kind",
  "scheduledAt",
  "durationMinutes",
  "interviewers",
  "location",
] as const;

export type SlotValues = {
  applicationId: string;
  kind: InterviewKindDto;
  scheduledAt: string;
  durationMinutes: string;
  /** Comma-separated, as the user types them. */
  interviewers: string;
  location: string;
};

export function valuesOf(interview?: InterviewResponse, applicationId?: string): SlotValues {
  return {
    applicationId: interview?.applicationId ?? applicationId ?? "",
    kind: interview?.kind ?? "video",
    scheduledAt: localInput(interview?.scheduledAt),
    durationMinutes: String(interview?.durationMinutes ?? 45),
    interviewers: (interview?.interviewers ?? []).join(", "),
    location: interview?.location ?? "",
  };
}

export function requestOf(v: SlotValues): ScheduleInterviewRequest {
  const minutes = Number(v.durationMinutes);
  return {
    applicationId: v.applicationId,
    kind: v.kind,
    scheduledAt: fromLocalInput(v.scheduledAt),
    durationMinutes: Number.isFinite(minutes) ? Math.round(minutes) : 0,
    interviewers: v.interviewers
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean),
    location: v.location,
  };
}

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

/** Open applications to pick from, newest first. */
function useApplicationChoices(enabled: boolean, scope: InterviewScope) {
  return useQuery({
    ...getPipelineApplicationsOptions({
      query: {
        limit: 100,
        sort: ["-stageChangedAt"],
        candidateId: scope.candidateId,
        jobId: scope.jobId,
      },
    }),
    enabled,
  });
}

/** What the screen scheduling an interview has fixed: its candidate's page, or its job's. */
export type InterviewScope = { candidateId?: string; jobId?: string; name?: string };

/** An interview's slot, for scheduling one (with its application) or moving one. */
export function InterviewForm({
  initial,
  save,
  submitLabel,
  pickApplication,
  scope = {},
  changedMeanwhile,
  onSaved,
}: {
  scope?: InterviewScope;
  initial: SlotValues;
  save: (body: ScheduleInterviewRequest) => Promise<unknown>;
  submitLabel: string;
  pickApplication: boolean;
  changedMeanwhile?: boolean;
  onSaved: () => void;
}) {
  const applications = useApplicationChoices(pickApplication, scope);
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
    name: "scheduledAt" | "durationMinutes" | "interviewers" | "location",
    label: string,
    props: React.ComponentProps<typeof Input> = {},
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`interview-${name}`}>{label}</FieldLabel>
          <Input
            id={`interview-${name}`}
            autoComplete="off"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
            aria-invalid={field.state.meta.errors.length > 0}
            aria-describedby={`interview-${name}-error`}
            {...props}
          />
          <FieldError id={`interview-${name}-error`} errors={errorsOf(field.state.meta.errors)} />
        </Field>
      )}
    </form.Field>
  );

  const open = applications.data?.items.filter(
    (a) => a.stage !== "placed" && a.stage !== "rejected",
  );

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        form.handleSubmit();
      }}
      className="grid gap-4"
    >
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="interview" />}
      {pickApplication && scope.name && (
        <FixedField
          id="interview-fixed"
          label={scope.candidateId ? "Candidate" : "Job"}
          value={scope.name}
        />
      )}
      {pickApplication && (
        <form.Field name="applicationId">
          {(field) => (
            <Field data-invalid={field.state.meta.errors.length > 0}>
              <FieldLabel htmlFor="interview-applicationId">{choiceLabel(scope)}</FieldLabel>
              <NativeSelect
                id="interview-applicationId"
                className="w-full"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.target.value)}
                aria-invalid={field.state.meta.errors.length > 0}
                aria-describedby="interview-applicationId-error"
              >
                <NativeSelectOption value="">
                  {applications.isPending
                    ? "Loading…"
                    : open?.length === 0
                      ? "No open applications"
                      : `Choose ${choiceLabel(scope).toLowerCase()}`}
                </NativeSelectOption>
                {open?.map((a) => (
                  <NativeSelectOption key={a.id} value={a.id}>
                    {choiceText(a, scope)}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
              <FieldError
                id="interview-applicationId-error"
                errors={errorsOf(field.state.meta.errors)}
              />
            </Field>
          )}
        </form.Field>
      )}
      <div className="grid gap-4 sm:grid-cols-2">
        <form.Field name="kind">
          {(field) => (
            <Field>
              <FieldLabel htmlFor="interview-kind">Kind</FieldLabel>
              <NativeSelect
                id="interview-kind"
                className="w-full"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.target.value as InterviewKindDto)}
              >
                {(Object.entries(kindLabels) as [InterviewKindDto, string][]).map(([v, t]) => (
                  <NativeSelectOption key={v} value={v}>
                    {t}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </Field>
          )}
        </form.Field>
        {text("durationMinutes", "Duration (minutes)", { type: "number", inputMode: "numeric" })}
      </div>
      {text("scheduledAt", "When", { type: "datetime-local" })}
      {text("interviewers", "Interviewers", { placeholder: "Ada Lovelace, Grace Hopper" })}
      {text("location", "Location", { placeholder: "Room, address or call link" })}
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe
          selector={(state) =>
            [state.isSubmitting, state.values.applicationId, state.values.scheduledAt] as const
          }
        >
          {([isSubmitting, applicationId, scheduledAt]) => (
            <Button type="submit" disabled={isSubmitting || !applicationId || !scheduledAt}>
              {submitLabel}
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}

/** The choice left once the screen fixes one side: the candidate's jobs, or the job's candidates. */
function choiceLabel(scope: InterviewScope): string {
  return scope.candidateId ? "Job" : scope.jobId ? "Candidate" : "Application";
}

function choiceText(a: ApplicationResponse, scope: InterviewScope): string {
  const candidate = a.candidateName ?? "Unknown candidate";
  const job = a.jobTitle ?? "Unknown job";
  return scope.candidateId ? job : scope.jobId ? candidate : `${candidate} · ${job}`;
}
