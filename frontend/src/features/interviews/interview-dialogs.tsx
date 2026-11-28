import {
  getInterviewsByIdOptions,
  getInterviewsQueryKey,
  postInterviewsByIdCancelMutation,
  postInterviewsMutation,
  putInterviewsByIdOutcomeMutation,
  putInterviewsByIdSlotMutation,
} from "@/api/@tanstack/react-query.gen";
import type { InterviewOutcomeDto, InterviewResponse } from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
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
import { Textarea } from "@/components/ui/textarea";
import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed, submitErrors } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { CalendarClockIcon, ClipboardCheckIcon, PlusIcon, XIcon } from "lucide-react";
import { useState } from "react";
import { InterviewForm, type InterviewScope, formFields, valuesOf } from "./interview-form";
import { outcomeLabels } from "./labels";

function who(interview: InterviewResponse) {
  return interview.candidateName ?? "this candidate";
}

/** The interview's latest version after a `412`, or the old one if the reload fails. */
function useReload(interview: InterviewResponse) {
  const queryClient = useQueryClient();
  const [version, setVersion] = useState(interview.version);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);
  const reload = async () => {
    void queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() });
    try {
      const latest = await queryClient.fetchQuery(
        getInterviewsByIdOptions({ path: { id: interview.id } }),
      );
      setVersion(latest.version);
      setChangedMeanwhile(true);
      return latest;
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };
  return { version, changedMeanwhile, setChangedMeanwhile, reload };
}

/** `scope` fixes the candidate or job when scheduled from its page: only its applications are offered. */
export function ScheduleInterviewDialog({
  applicationId,
  scope,
  variant = "default",
  size = "default",
}: {
  applicationId?: string;
  scope?: InterviewScope;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
}) {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postInterviewsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() }),
  });
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> Schedule interview
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Schedule interview</DialogTitle>
        </DialogHeader>
        <InterviewForm
          initial={valuesOf(undefined, applicationId)}
          pickApplication
          scope={scope}
          submitLabel="Schedule"
          save={(body) => create.mutateAsync({ body })}
          onSaved={() => {
            toast.add({ type: "success", title: "Interview scheduled" });
            setOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

export function RescheduleInterviewDialog({ interview }: { interview: InterviewResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Reschedule the interview with ${who(interview)}`}
          />
        }
      >
        <CalendarClockIcon />
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Reschedule interview</DialogTitle>
        </DialogHeader>
        <Reschedule interview={interview} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function Reschedule({ interview, onSaved }: { interview: InterviewResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const move = useMutation({
    ...putInterviewsByIdSlotMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() }),
  });
  const { version, changedMeanwhile, setChangedMeanwhile, reload } = useReload(interview);
  return (
    <InterviewForm
      initial={valuesOf(interview)}
      pickApplication={false}
      submitLabel="Save"
      changedMeanwhile={changedMeanwhile}
      save={async ({ applicationId: _, ...slot }) => {
        setChangedMeanwhile(false);
        try {
          await move.mutateAsync({
            path: { id: interview.id },
            headers: ifMatch(version),
            body: slot,
          });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          throw error;
        }
      }}
      onSaved={() => {
        toast.add({ type: "success", title: "Interview moved" });
        onSaved();
      }}
    />
  );
}

export function RecordOutcomeDialog({ interview }: { interview: InterviewResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Record the outcome for ${who(interview)}`}
          />
        }
      >
        <ClipboardCheckIcon />
      </DialogTrigger>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Interview outcome</DialogTitle>
        </DialogHeader>
        <RecordOutcome interview={interview} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

const outcomeFields = ["outcome", "feedback"] as const;

function RecordOutcome({
  interview,
  onSaved,
}: { interview: InterviewResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const record = useMutation({
    ...putInterviewsByIdOutcomeMutation(),
    meta: { formFields: outcomeFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() }),
  });
  const { version, changedMeanwhile, setChangedMeanwhile, reload } = useReload(interview);
  const form = useForm({
    defaultValues: {
      outcome: (interview.outcome ?? "passed") as InterviewOutcomeDto,
      feedback: interview.feedback,
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        setChangedMeanwhile(false);
        try {
          await record.mutateAsync({
            path: { id: interview.id },
            headers: ifMatch(version),
            body: value,
          });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Outcome recorded" });
      onSaved();
    },
  });
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        form.handleSubmit();
      }}
      className="grid gap-4"
    >
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="interview" />}
      <form.Field name="outcome">
        {(field) => (
          <Field>
            <FieldLabel htmlFor="interview-outcome">Outcome</FieldLabel>
            <NativeSelect
              id="interview-outcome"
              className="w-full"
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value as InterviewOutcomeDto)}
            >
              {(Object.entries(outcomeLabels) as [InterviewOutcomeDto, string][]).map(([v, t]) => (
                <NativeSelectOption key={v} value={v}>
                  {t}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </Field>
        )}
      </form.Field>
      <form.Field name="feedback">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="interview-feedback">Feedback</FieldLabel>
            <Textarea
              id="interview-feedback"
              rows={5}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-describedby="interview-feedback-error"
            />
            <FieldError
              id="interview-feedback-error"
              errors={field.state.meta.errors.map((m) => ({ message: String(m) }))}
            />
          </Field>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe selector={(state) => state.isSubmitting}>
          {(isSubmitting) => (
            <Button type="submit" disabled={isSubmitting}>
              Save outcome
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}

export function CancelInterviewButton({ interview }: { interview: InterviewResponse }) {
  const queryClient = useQueryClient();
  const cancel = useMutation({
    ...postInterviewsByIdCancelMutation(),
    onSuccess: () => {
      toast.add({ type: "success", title: "Interview cancelled" });
      return queryClient.invalidateQueries({ queryKey: getInterviewsQueryKey() });
    },
  });
  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Cancel the interview with ${who(interview)}`}
          />
        }
      >
        <XIcon />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Cancel this interview?</AlertDialogTitle>
          <AlertDialogDescription>
            The interview with {who(interview)} is cancelled and can't be moved again. Schedule a
            new one if it should still happen.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep it</AlertDialogCancel>
          <AlertDialogAction
            onClick={() =>
              cancel.mutate({ path: { id: interview.id }, headers: ifMatch(interview.version) })
            }
          >
            Cancel interview
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
