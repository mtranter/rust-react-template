import type { ClientRequest, ClientResponse, ClientStatusDto } from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import { Button } from "@/components/ui/button";
import { DialogClose, DialogFooter } from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { submitErrors } from "@/lib/api-errors";
import { useForm } from "@tanstack/react-form";
import { PlusIcon, TrashIcon } from "lucide-react";

export const formFields = [
  "name",
  "industry",
  "website",
  "feeBasisPoints",
  "feePercent",
  "status",
  "owner",
  "notes",
  "contacts",
] as const;

export const statusLabels: Record<ClientStatusDto, string> = {
  prospect: "Prospect",
  active: "Active",
  dormant: "Dormant",
};

type ContactValues = { id?: string; name: string; title: string; email: string; phone: string };

export type ClientValues = {
  name: string;
  industry: string;
  website: string;
  /** As the user types it: a percentage of first-year salary. */
  feePercent: string;
  status: ClientStatusDto;
  owner: string;
  notes: string;
  contacts: ContactValues[];
};

export function valuesOf(client?: ClientResponse): ClientValues {
  return {
    name: client?.name ?? "",
    industry: client?.industry ?? "",
    website: client?.website ?? "",
    feePercent: client ? String(client.feeBasisPoints / 100) : "20",
    status: client?.status ?? "prospect",
    owner: client?.owner ?? "",
    notes: client?.notes ?? "",
    contacts: (client?.contacts ?? []).map((c) => ({
      id: c.id,
      name: c.name,
      title: c.title ?? "",
      email: c.email ?? "",
      phone: c.phone ?? "",
    })),
  };
}

const blank = (v: string) => (v.trim() === "" ? undefined : v);

export function requestOf(v: ClientValues): ClientRequest {
  const percent = Number(v.feePercent);
  return {
    name: v.name,
    industry: blank(v.industry),
    website: blank(v.website),
    // An unparseable fee is sent out of range, so the server names the field.
    feeBasisPoints: Number.isFinite(percent) && percent >= 0 ? Math.round(percent * 100) : 100001,
    status: v.status,
    owner: blank(v.owner),
    notes: v.notes,
    contacts: v.contacts.map((c) => ({
      id: c.id,
      name: c.name,
      title: blank(c.title),
      email: blank(c.email),
      phone: blank(c.phone),
    })),
  };
}

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

/** A client's whole details, for creating one or editing one in a dialog. */
export function ClientForm({
  initial,
  save,
  submitLabel,
  changedMeanwhile,
  onSaved,
}: {
  initial: ClientValues;
  save: (body: ClientRequest) => Promise<unknown>;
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
          const errors = submitErrors(error);
          // The server names the fee `feeBasisPoints`; the input is the percentage.
          const fee = errors.fields.feeBasisPoints;
          if (fee) errors.fields.feePercent = fee;
          return errors;
        }
      },
    },
    onSubmit: onSaved,
  });

  const text = (
    name: "name" | "industry" | "website" | "owner" | "feePercent",
    label: string,
    props: React.ComponentProps<typeof Input> = {},
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`client-${name}`}>{label}</FieldLabel>
          <Input
            id={`client-${name}`}
            autoComplete="off"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
            aria-invalid={field.state.meta.errors.length > 0}
            aria-describedby={`client-${name}-error`}
            {...props}
          />
          <FieldError id={`client-${name}-error`} errors={errorsOf(field.state.meta.errors)} />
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
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="client" />}
      {text("name", "Company name")}
      <div className="grid gap-4 sm:grid-cols-2">
        {text("industry", "Industry")}
        {text("website", "Website")}
        {text("feePercent", "Fee (% of first-year salary)", {
          inputMode: "decimal",
          type: "number",
          step: "0.01",
        })}
        <form.Field name="status">
          {(field) => (
            <Field>
              <FieldLabel htmlFor="client-status">Status</FieldLabel>
              <NativeSelect
                id="client-status"
                className="w-full"
                value={field.state.value}
                onChange={(e) => field.handleChange(e.target.value as ClientStatusDto)}
              >
                {Object.entries(statusLabels).map(([value, label]) => (
                  <NativeSelectOption key={value} value={value}>
                    {label}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </Field>
          )}
        </form.Field>
      </div>
      {text("owner", "Owner (recruiter)")}
      <form.Field name="notes">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="client-notes">Notes</FieldLabel>
            <Textarea
              id="client-notes"
              rows={3}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-describedby="client-notes-error"
            />
            <FieldError id="client-notes-error" errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <form.Field name="contacts" mode="array">
        {(contacts) => (
          <fieldset className="grid gap-3">
            <legend className="mb-2 text-sm font-medium">Contacts</legend>
            <FieldError errors={errorsOf(contacts.state.meta.errors)} />
            {contacts.state.value.map((contact, i) => (
              <div
                key={contact.id ?? `new-${i}`}
                className="grid gap-2 rounded-lg border p-3 sm:grid-cols-2"
              >
                {(["name", "title", "email", "phone"] as const).map((part) => (
                  <form.Field key={part} name={`contacts[${i}].${part}`}>
                    {(field) => (
                      <Field data-invalid={field.state.meta.errors.length > 0}>
                        <FieldLabel htmlFor={`contact-${i}-${part}`}>
                          {{ name: "Name", title: "Role", email: "Email", phone: "Phone" }[part]}
                        </FieldLabel>
                        <Input
                          id={`contact-${i}-${part}`}
                          autoComplete="off"
                          value={field.state.value}
                          onChange={(e) => field.handleChange(e.target.value)}
                          aria-invalid={field.state.meta.errors.length > 0}
                        />
                        <FieldError errors={errorsOf(field.state.meta.errors)} />
                      </Field>
                    )}
                  </form.Field>
                ))}
                <div className="sm:col-span-2 flex justify-end">
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => contacts.removeValue(i)}
                    aria-label={`Remove contact ${contact.name || i + 1}`}
                  >
                    <TrashIcon /> Remove
                  </Button>
                </div>
              </div>
            ))}
            <div>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => contacts.pushValue({ name: "", title: "", email: "", phone: "" })}
              >
                <PlusIcon /> Add contact
              </Button>
            </div>
          </fieldset>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe selector={(state) => [state.isSubmitting, state.values.name] as const}>
          {([isSubmitting, name]) => (
            <Button type="submit" disabled={isSubmitting || !name}>
              {submitLabel}
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}
