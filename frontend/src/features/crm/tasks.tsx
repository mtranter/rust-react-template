import {
  getCrmTasksMineOptions,
  getCrmTasksMineQueryKey,
  getCrmTasksOptions,
  getCrmTasksQueryKey,
  postCrmTasksMutation,
  putCrmTasksByIdDoneMutation,
} from "@/api/@tanstack/react-query.gen";
import type { CrmDueDto, CrmSubjectDto, CrmTaskResponse } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
import { isPreconditionFailed, submitErrors } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { PlusIcon } from "lucide-react";
import { useState } from "react";
import { dueLabels, formatDate, subjectName, todayUtc } from "./labels";
import { type PickedSubject, SubjectPicker } from "./subject-picker";

/** Which tasks a view shows: the caller's own by due window, or everyone's open or done. */
export type TaskView = { mine: true; due: CrmDueDto } | { mine: false; done: boolean };

const formFields = ["title", "notes", "dueOn", "owner", "subject"] as const;

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

export function TaskViewPicker({
  view,
  onChange,
}: {
  view: TaskView;
  onChange: (view: TaskView) => void;
}) {
  const value = view.mine ? view.due : view.done ? "allDone" : "allOpen";
  return (
    <Field className="max-w-xs">
      <FieldLabel htmlFor="tasks-view">Show</FieldLabel>
      <NativeSelect
        id="tasks-view"
        className="w-full"
        value={value}
        onChange={(e) => {
          const v = e.target.value;
          if (v === "allOpen") onChange({ mine: false, done: false });
          else if (v === "allDone") onChange({ mine: false, done: true });
          else onChange({ mine: true, due: v as CrmDueDto });
        }}
      >
        {Object.entries(dueLabels).map(([v, label]) => (
          <NativeSelectOption key={v} value={v}>
            Mine: {label.toLowerCase()}
          </NativeSelectOption>
        ))}
        <NativeSelectOption value="allOpen">Everyone's open tasks</NativeSelectOption>
        <NativeSelectOption value="allDone">Everyone's done tasks</NativeSelectOption>
      </NativeSelect>
    </Field>
  );
}

export function TaskList({
  view,
  subject,
  empty = "No tasks here. Nice.",
}: {
  view: TaskView;
  /** Only the tasks about this candidate, client or contact (with `mine: false`). */
  subject?: CrmSubjectDto;
  empty?: string;
}) {
  const mine = useQuery({
    ...getCrmTasksMineOptions({ query: { due: view.mine ? view.due : undefined, limit: 100 } }),
    enabled: view.mine,
  });
  const all = useQuery({
    ...getCrmTasksOptions({
      query: {
        done: view.mine ? undefined : view.done,
        subjectKind: subject?.kind,
        subjectId: subject?.id,
        limit: 100,
        sort: ["dueOn"],
      },
    }),
    enabled: !view.mine,
  });
  const tasks = view.mine ? mine : all;
  if (tasks.isError)
    return (
      <p role="alert" className="text-destructive">
        Failed to load tasks.
      </p>
    );
  if (tasks.isPending) return <p className="text-muted-foreground">Loading…</p>;
  return tasks.data.items.length === 0 ? (
    <EmptySection>{empty}</EmptySection>
  ) : (
    <ul className="divide-y rounded-lg border bg-card" aria-label="Tasks">
      {tasks.data.items.map((t) => (
        <TaskRow key={t.id} task={t} showSubject={!subject} />
      ))}
    </ul>
  );
}

function TaskRow({ task, showSubject }: { task: CrmTaskResponse; showSubject: boolean }) {
  const queryClient = useQueryClient();
  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: getCrmTasksQueryKey() });
    void queryClient.invalidateQueries({ queryKey: getCrmTasksMineQueryKey() });
  };
  const setDone = useMutation({
    ...putCrmTasksByIdDoneMutation(),
    meta: { reports: ["precondition_failed"] },
    onSettled: invalidate,
    onError: (error) => {
      if (isPreconditionFailed(error))
        toast.add({ type: "error", title: "The task changed meanwhile: reloaded, try again" });
    },
  });
  const overdue = !task.done && task.dueOn < todayUtc();
  return (
    <li className="flex items-start gap-3 p-3">
      <Checkbox
        className="mt-0.5"
        checked={task.done}
        disabled={setDone.isPending}
        aria-label={`${task.done ? "Reopen" : "Complete"} ${task.title}`}
        onCheckedChange={(checked) =>
          setDone.mutate({
            path: { id: task.id },
            headers: ifMatch(task.version),
            body: { done: Boolean(checked) },
          })
        }
      />
      <div className="min-w-0 flex-1 space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          <span
            className={
              task.done ? "text-muted-foreground text-sm line-through" : "font-medium text-sm"
            }
          >
            {task.title}
          </span>
        </div>
        <div className="text-xs text-muted-foreground">
          <span className={overdue ? "font-medium text-destructive" : undefined}>
            {overdue ? "Overdue since" : "Due"} {formatDate(`${task.dueOn}T00:00:00Z`)}
          </span>
          {showSubject && task.subject && <> · {subjectName(task.subject)}</>} · {task.owner}
        </div>
        {task.notes && <p className="whitespace-pre-wrap text-sm">{task.notes}</p>}
      </div>
    </li>
  );
}

/** A follow-up, about `subject` if given (a record's page), else one picked here. */
export function NewTaskDialog({
  subject,
  variant = "default",
  size = "default",
}: {
  subject?: PickedSubject;
  variant?: "default" | "outline" | "ghost";
  size?: "default" | "sm";
} = {}) {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postCrmTasksMutation(),
    meta: { formFields },
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: getCrmTasksQueryKey() });
      void queryClient.invalidateQueries({ queryKey: getCrmTasksMineQueryKey() });
    },
  });
  const form = useForm({
    defaultValues: {
      title: "",
      notes: "",
      dueOn: todayUtc(),
      owner: "",
      subject,
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        try {
          const subject = value.subject
            ? { kind: value.subject.kind, id: value.subject.id, clientId: value.subject.clientId }
            : undefined;
          await create.mutateAsync({
            body: {
              title: value.title,
              notes: value.notes,
              dueOn: value.dueOn,
              owner: value.owner.trim() || undefined,
              subject,
            },
          });
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Task added" });
      form.reset();
      setOpen(false);
    },
  });

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button variant={variant} size={size} />}>
        <PlusIcon /> {subject ? "Add follow-up" : "New task"}
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>New follow-up task</DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            form.handleSubmit();
          }}
        >
          <form.Field name="title">
            {(field) => (
              <Field data-invalid={field.state.meta.errors.length > 0}>
                <FieldLabel htmlFor="task-title">Title</FieldLabel>
                <Input
                  id="task-title"
                  autoComplete="off"
                  value={field.state.value}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
                <FieldError errors={errorsOf(field.state.meta.errors)} />
              </Field>
            )}
          </form.Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <form.Field name="dueOn">
              {(field) => (
                <Field data-invalid={field.state.meta.errors.length > 0}>
                  <FieldLabel htmlFor="task-due">Due</FieldLabel>
                  <Input
                    id="task-due"
                    type="date"
                    value={field.state.value}
                    onChange={(e) => field.handleChange(e.target.value)}
                  />
                  <FieldError errors={errorsOf(field.state.meta.errors)} />
                </Field>
              )}
            </form.Field>
            <form.Field name="owner">
              {(field) => (
                <Field data-invalid={field.state.meta.errors.length > 0}>
                  <FieldLabel htmlFor="task-owner">Owner (blank for you)</FieldLabel>
                  <Input
                    id="task-owner"
                    autoComplete="off"
                    value={field.state.value}
                    onChange={(e) => field.handleChange(e.target.value)}
                  />
                  <FieldError errors={errorsOf(field.state.meta.errors)} />
                </Field>
              )}
            </form.Field>
          </div>
          <form.Field name="subject">
            {(field) => (
              <SubjectPicker
                id="task-subject"
                fixed={!!subject}
                label="About (optional)"
                value={field.state.value}
                onChange={(v) => field.handleChange(v)}
              />
            )}
          </form.Field>
          <form.Field name="notes">
            {(field) => (
              <Field>
                <FieldLabel htmlFor="task-notes">Notes</FieldLabel>
                <Textarea
                  id="task-notes"
                  rows={3}
                  value={field.state.value}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
              </Field>
            )}
          </form.Field>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <form.Subscribe selector={(s) => [s.isSubmitting, s.values.title] as const}>
              {([submitting, title]) => (
                <Button type="submit" disabled={submitting || !title}>
                  Add task
                </Button>
              )}
            </form.Subscribe>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
