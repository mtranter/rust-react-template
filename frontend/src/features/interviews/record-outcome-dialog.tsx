import {
  getInterviewsQueryKey,
  putInterviewsByIdOutcomeMutation,
} from "@/api/@tanstack/react-query.gen";
import type { InterviewOutcomeDto, InterviewResponse } from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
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
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ClipboardCheckIcon } from "lucide-react";
import { useState } from "react";
import { outcomeLabels } from "./labels";
import { useInterviewEdit, who } from "./use-interview-edit";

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
  const { changedMeanwhile, run } = useInterviewEdit(interview);
  const form = useForm({
    defaultValues: {
      outcome: (interview.outcome ?? "passed") as InterviewOutcomeDto,
      feedback: interview.feedback,
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        try {
          await run((headers) =>
            record.mutateAsync({ path: { id: interview.id }, headers, body: value }),
          );
        } catch (error) {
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
