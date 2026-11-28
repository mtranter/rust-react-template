import type {
  CandidateProfileRequest,
  CandidateResponse,
  CandidateStatus,
  RemotePreference,
  Seniority,
} from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import { Button } from "@/components/ui/button";
import { DialogClose, DialogFooter } from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { remoteLabels, seniorityLabels, statusLabels } from "./labels";

/** The profile as the form holds it: every field a string the inputs edit. */
export type ProfileDraft = {
  name: string;
  email: string;
  skills: string;
  seniority: Seniority;
  location: string;
  remotePreference: RemotePreference;
  salaryExpectation: string;
  status: CandidateStatus;
  notes: string;
};

export const formFields = [
  "name",
  "email",
  "skills",
  "seniority",
  "location",
  "remotePreference",
  "salaryExpectation",
  "status",
  "notes",
] as const;

export const emptyDraft: ProfileDraft = {
  name: "",
  email: "",
  skills: "",
  seniority: "mid",
  location: "",
  remotePreference: "hybrid",
  salaryExpectation: "",
  status: "active",
  notes: "",
};

export function draftOf(c: CandidateResponse): ProfileDraft {
  return {
    name: c.name,
    email: c.email ?? "",
    skills: c.skills.join(", "),
    seniority: c.seniority,
    location: c.location,
    remotePreference: c.remotePreference,
    salaryExpectation: c.salaryExpectation === undefined ? "" : String(c.salaryExpectation),
    status: c.status,
    notes: c.notes,
  };
}

/** A salary that isn't a whole number is sent as one the server refuses, so its error shows on the field. */
export function requestOf(d: ProfileDraft): CandidateProfileRequest {
  const salary = d.salaryExpectation.replace(/[,\s]/g, "");
  return {
    name: d.name,
    email: d.email.trim() || undefined,
    skills: d.skills
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean),
    seniority: d.seniority,
    location: d.location,
    remotePreference: d.remotePreference,
    salaryExpectation:
      salary === "" ? undefined : Number.isInteger(Number(salary)) ? Number(salary) : -1,
    status: d.status,
    notes: d.notes,
  };
}

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

type TextName = "name" | "email" | "skills" | "location" | "salaryExpectation";
type SelectName = "seniority" | "status" | "remotePreference";

/** A candidate's whole profile, for registering one or editing one in a dialog. */
export function CandidateForm({
  initial,
  save,
  submitLabel,
  changedMeanwhile,
  onSaved,
}: {
  initial: ProfileDraft;
  save: (body: CandidateProfileRequest) => Promise<unknown>;
  submitLabel: string;
  changedMeanwhile?: boolean;
  onSaved: () => void;
}) {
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

  const text = (name: TextName, label: string, props: React.ComponentProps<typeof Input> = {}) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`candidate-${name}`}>{label}</FieldLabel>
          <Input
            id={`candidate-${name}`}
            autoComplete="off"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
            aria-invalid={field.state.meta.errors.length > 0}
            aria-describedby={`candidate-${name}-error`}
            {...props}
          />
          <FieldError id={`candidate-${name}-error`} errors={errorsOf(field.state.meta.errors)} />
        </Field>
      )}
    </form.Field>
  );

  const select = (name: SelectName, label: string, options: Record<string, string>) => (
    <form.Field name={name}>
      {(field) => (
        <Field>
          <FieldLabel htmlFor={`candidate-${name}`}>{label}</FieldLabel>
          <NativeSelect
            id={`candidate-${name}`}
            className="w-full"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value as never)}
          >
            {Object.entries(options).map(([value, optionLabel]) => (
              <NativeSelectOption key={value} value={value}>
                {optionLabel}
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
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="candidate" />}
      <div className="grid gap-4 sm:grid-cols-2">
        {text("name", "Name")}
        {text("email", "Email", { type: "email" })}
      </div>
      {text("skills", "Skills", { placeholder: "Rust, React, PostgreSQL" })}
      <div className="grid gap-4 sm:grid-cols-2">
        {select("seniority", "Seniority", seniorityLabels)}
        {select("status", "Status", statusLabels)}
        {text("location", "Location")}
        {select("remotePreference", "Remote preference", remoteLabels)}
        {text("salaryExpectation", "Salary expectation (yearly)", { inputMode: "numeric" })}
      </div>
      <form.Field name="notes">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="candidate-notes">Notes</FieldLabel>
            <Textarea
              id="candidate-notes"
              rows={4}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-invalid={field.state.meta.errors.length > 0}
              aria-describedby="candidate-notes-error"
            />
            <FieldError id="candidate-notes-error" errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe selector={(state) => [state.isSubmitting, state.values.name] as const}>
          {([isSubmitting, name]) => (
            <Button type="submit" disabled={isSubmitting || !name.trim()}>
              {submitLabel}
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}
