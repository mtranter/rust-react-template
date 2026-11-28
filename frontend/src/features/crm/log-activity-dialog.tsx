import {
  getCrmActivitiesQueryKey,
  postCrmActivitiesMutation,
} from "@/api/@tanstack/react-query.gen";
import type { CrmActivityKindDto } from "@/api/types.gen";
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
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { toast } from "@/components/ui/toast";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { PlusIcon } from "lucide-react";
import { useState } from "react";
import { activityKindLabels } from "./labels";
import { type PickedSubject, SubjectPicker } from "./subject-picker";

const formFields = ["subject", "kind", "summary", "body", "occurredAt"] as const;

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

/** Logs a call, email, meeting or note, against `subject` if given, else one picked here. */
export function LogActivityDialog({
  subject,
  variant = "default",
  size = "default",
}: {
  subject?: PickedSubject;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
}) {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const log = useMutation({
    ...postCrmActivitiesMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getCrmActivitiesQueryKey() }),
  });
  const form = useForm({
    defaultValues: {
      subject: subject as PickedSubject | undefined,
      kind: "call" as CrmActivityKindDto,
      summary: "",
      body: "",
      occurredAt: "",
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        if (!value.subject) return { form: "", fields: { subject: "Pick who this was with" } };
        try {
          const { label: _, ...picked } = value.subject;
          await log.mutateAsync({
            body: {
              subject: picked,
              kind: value.kind,
              summary: value.summary,
              body: value.body,
              occurredAt: value.occurredAt ? new Date(value.occurredAt).toISOString() : undefined,
            },
          });
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Activity logged" });
      form.reset();
      setOpen(false);
    },
  });

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> Log activity
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Log activity</DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            form.handleSubmit();
          }}
        >
          <form.Field name="subject">
            {(field) => (
              <div>
                <SubjectPicker
                  id="activity-subject"
                  fixed={!!subject}
                  label="With"
                  value={field.state.value}
                  onChange={(v) => field.handleChange(v)}
                />
                <FieldError errors={errorsOf(field.state.meta.errors)} />
              </div>
            )}
          </form.Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <form.Field name="kind">
              {(field) => (
                <Field>
                  <FieldLabel htmlFor="activity-kind">Kind</FieldLabel>
                  <NativeSelect
                    id="activity-kind"
                    className="w-full"
                    value={field.state.value}
                    onChange={(e) => field.handleChange(e.target.value as CrmActivityKindDto)}
                  >
                    {Object.entries(activityKindLabels).map(([v, label]) => (
                      <NativeSelectOption key={v} value={v}>
                        {label}
                      </NativeSelectOption>
                    ))}
                  </NativeSelect>
                </Field>
              )}
            </form.Field>
            <form.Field name="occurredAt">
              {(field) => (
                <Field data-invalid={field.state.meta.errors.length > 0}>
                  <FieldLabel htmlFor="activity-at">When (blank for now)</FieldLabel>
                  <Input
                    id="activity-at"
                    type="datetime-local"
                    value={field.state.value}
                    onChange={(e) => field.handleChange(e.target.value)}
                  />
                  <FieldError errors={errorsOf(field.state.meta.errors)} />
                </Field>
              )}
            </form.Field>
          </div>
          <form.Field name="summary">
            {(field) => (
              <Field data-invalid={field.state.meta.errors.length > 0}>
                <FieldLabel htmlFor="activity-summary">Summary</FieldLabel>
                <Input
                  id="activity-summary"
                  autoComplete="off"
                  value={field.state.value}
                  onChange={(e) => field.handleChange(e.target.value)}
                  aria-invalid={field.state.meta.errors.length > 0}
                />
                <FieldError errors={errorsOf(field.state.meta.errors)} />
              </Field>
            )}
          </form.Field>
          <form.Field name="body">
            {(field) => (
              <Field data-invalid={field.state.meta.errors.length > 0}>
                <FieldLabel htmlFor="activity-body">Notes</FieldLabel>
                <Textarea
                  id="activity-body"
                  rows={4}
                  value={field.state.value}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
                <FieldError errors={errorsOf(field.state.meta.errors)} />
              </Field>
            )}
          </form.Field>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <form.Subscribe selector={(s) => [s.isSubmitting, s.values.summary] as const}>
              {([submitting, summary]) => (
                <Button type="submit" disabled={submitting || !summary}>
                  Log
                </Button>
              )}
            </form.Subscribe>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
