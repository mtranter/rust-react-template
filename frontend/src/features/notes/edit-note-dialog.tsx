import {
  getNotesByIdOptions,
  getNotesQueryKey,
  patchNotesByIdMutation,
} from "@/api/@tanstack/react-query.gen";
import type { NoteResponse } from "@/api/types.gen";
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
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { toast } from "@/components/ui/toast";
import { errorsOf, submitErrors } from "@/lib/api-errors";
import { useVersionedEdit } from "@/lib/use-versioned-edit";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { PencilIcon } from "lucide-react";
import { useState } from "react";

const formFields = ["title", "body"] as const;

/** Edits a note's title and body in a dialog, opened from its row. */
export function EditNoteDialog({ note }: { note: NoteResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={<Button variant="ghost" size="icon-sm" aria-label={`Edit ${note.title}`} />}
      >
        <PencilIcon />
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Edit note</DialogTitle>
        </DialogHeader>
        <EditNoteForm note={note} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function EditNoteForm({ note, onSaved }: { note: NoteResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const edit = useMutation({
    ...patchNotesByIdMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getNotesQueryKey() }),
  });

  // An edit replaces the whole note, so `archiveAt`, which this form doesn't show, is sent back as
  // read: leaving it out would cancel the note's archive.
  const [archiveAt, setArchiveAt] = useState(note.archiveAt);
  const { changedMeanwhile, run } = useVersionedEdit({
    initialVersion: note.version,
    fetchLatest: () => queryClient.fetchQuery(getNotesByIdOptions({ path: { id: note.id } })),
    invalidate: getNotesQueryKey(),
    onReloaded: (latest) => setArchiveAt(latest.archiveAt),
  });

  const form = useForm({
    defaultValues: { title: note.title, body: note.body },
    validators: {
      onSubmitAsync: async ({ value }) => {
        try {
          await run((headers) =>
            edit.mutateAsync({ path: { id: note.id }, headers, body: { ...value, archiveAt } }),
          );
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Note saved" });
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
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="note" />}
      <form.Field name="title">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="edit-note-title">Title</FieldLabel>
            <Input
              id="edit-note-title"
              autoComplete="off"
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-invalid={field.state.meta.errors.length > 0}
              aria-describedby="edit-note-title-error"
            />
            <FieldError id="edit-note-title-error" errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <form.Field name="body">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="edit-note-body">Body</FieldLabel>
            <Textarea
              id="edit-note-body"
              rows={6}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-invalid={field.state.meta.errors.length > 0}
              aria-describedby="edit-note-body-error"
            />
            <FieldError id="edit-note-body-error" errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe selector={(state) => [state.isSubmitting, state.values.title]}>
          {([isSubmitting, title]) => (
            <Button type="submit" disabled={!!isSubmitting || !title}>
              Save
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}
