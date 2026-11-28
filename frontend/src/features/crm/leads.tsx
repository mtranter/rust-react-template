import {
  getCrmLeadsOptions,
  getCrmLeadsQueryKey,
  postClientsMutation,
  postCrmLeadsMutation,
  putCrmLeadsByIdConversionMutation,
  putCrmLeadsByIdStageMutation,
} from "@/api/@tanstack/react-query.gen";
import type { CrmLeadResponse, CrmLeadStageDto } from "@/api/types.gen";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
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
import { Building2Icon, PlusIcon } from "lucide-react";
import { useState } from "react";
import { stageLabels, stages } from "./labels";

const formFields = [
  "company",
  "contactName",
  "contactEmail",
  "estimatedValue",
  "owner",
  "notes",
] as const;

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

const money = new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 });

/** The business-development pipeline as a board, a column per stage. */
export function LeadBoard() {
  const leads = useQuery(getCrmLeadsOptions({ query: { limit: 100 } }));
  if (leads.isError)
    return (
      <p role="alert" className="text-destructive">
        Failed to load leads.
      </p>
    );
  if (leads.isPending) return <p className="text-muted-foreground">Loading…</p>;
  const byStage = (stage: CrmLeadStageDto) => leads.data.items.filter((l) => l.stage === stage);
  return (
    <div className="grid gap-3 md:grid-cols-3 xl:grid-cols-6">
      {stages.map((stage) => {
        const items = byStage(stage);
        const total = items.reduce((sum, l) => sum + (l.estimatedValue ?? 0), 0);
        return (
          <section key={stage} aria-label={stageLabels[stage]} className="space-y-2">
            <h2 className="flex items-baseline justify-between text-sm font-medium">
              {stageLabels[stage]} <span className="text-muted-foreground">{items.length}</span>
            </h2>
            {total > 0 && <p className="text-xs text-muted-foreground">{money.format(total)}</p>}
            {items.map((lead) => (
              <LeadCard key={lead.id} lead={lead} />
            ))}
          </section>
        );
      })}
    </div>
  );
}

function LeadCard({ lead }: { lead: CrmLeadResponse }) {
  const queryClient = useQueryClient();
  const move = useMutation({
    ...putCrmLeadsByIdStageMutation(),
    meta: { reports: ["precondition_failed"] },
    onSettled: () => queryClient.invalidateQueries({ queryKey: getCrmLeadsQueryKey() }),
    onError: (error) => {
      if (isPreconditionFailed(error))
        toast.add({ type: "error", title: "The lead changed meanwhile: reloaded, try again" });
    },
  });
  return (
    <Card size="sm">
      <CardHeader>
        <CardTitle>{lead.company}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-2 text-sm">
        {lead.contactName && <p className="text-muted-foreground">{lead.contactName}</p>}
        {lead.estimatedValue != null && <p>{money.format(lead.estimatedValue)}</p>}
        {lead.clientId ? (
          <Badge variant="success">Converted to client</Badge>
        ) : (
          <>
            <NativeSelect
              aria-label={`Stage of ${lead.company}`}
              className="w-full"
              value={lead.stage}
              disabled={move.isPending}
              onChange={(e) =>
                move.mutate({
                  path: { id: lead.id },
                  headers: ifMatch(lead.version),
                  body: { stage: e.target.value as CrmLeadStageDto },
                })
              }
            >
              {stages.map((s) => (
                <NativeSelectOption key={s} value={s}>
                  {stageLabels[s]}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            {lead.stage === "won" && <ConvertButton lead={lead} />}
          </>
        )}
      </CardContent>
    </Card>
  );
}

/** Makes the won lead's client in `clients`, then links the lead to it. */
function ConvertButton({ lead }: { lead: CrmLeadResponse }) {
  const queryClient = useQueryClient();
  const createClient = useMutation(postClientsMutation());
  const convert = useMutation(putCrmLeadsByIdConversionMutation());
  const busy = createClient.isPending || convert.isPending;
  return (
    <Button
      size="sm"
      variant="outline"
      className="w-full"
      disabled={busy}
      onClick={async () => {
        try {
          const client = await createClient.mutateAsync({
            body: {
              name: lead.company,
              feeBasisPoints: 2000,
              status: "active",
              owner: lead.owner,
              notes: lead.notes,
              contacts: lead.contactName
                ? [{ name: lead.contactName, email: lead.contactEmail }]
                : [],
            },
          });
          await convert.mutateAsync({
            path: { id: lead.id },
            headers: ifMatch(lead.version),
            body: { clientId: client.id },
          });
          toast.add({ type: "success", title: `${lead.company} is now a client` });
        } catch {
          // Already toasted by the query client.
        } finally {
          void queryClient.invalidateQueries({ queryKey: getCrmLeadsQueryKey() });
        }
      }}
    >
      <Building2Icon /> Convert to client
    </Button>
  );
}

export function NewLeadDialog() {
  const [open, setOpen] = useState(false);
  const queryClient = useQueryClient();
  const create = useMutation({
    ...postCrmLeadsMutation(),
    meta: { formFields },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: getCrmLeadsQueryKey() }),
  });
  const form = useForm({
    defaultValues: {
      company: "",
      contactName: "",
      contactEmail: "",
      estimatedValue: "",
      owner: "",
      notes: "",
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        const blank = (v: string) => v.trim() || undefined;
        const n = Number(value.estimatedValue);
        try {
          await create.mutateAsync({
            body: {
              company: value.company,
              contactName: blank(value.contactName),
              contactEmail: blank(value.contactEmail),
              estimatedValue: value.estimatedValue.trim() && Number.isFinite(n) ? n : undefined,
              owner: blank(value.owner),
              notes: value.notes,
            },
          });
        } catch (error) {
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Lead opened" });
      form.reset();
      setOpen(false);
    },
  });

  const text = (
    name: "company" | "contactName" | "contactEmail" | "estimatedValue" | "owner",
    label: string,
    props: React.ComponentProps<typeof Input> = {},
  ) => (
    <form.Field name={name}>
      {(field) => (
        <Field data-invalid={field.state.meta.errors.length > 0}>
          <FieldLabel htmlFor={`lead-${name}`}>{label}</FieldLabel>
          <Input
            id={`lead-${name}`}
            autoComplete="off"
            value={field.state.value}
            onChange={(e) => field.handleChange(e.target.value)}
            aria-invalid={field.state.meta.errors.length > 0}
            {...props}
          />
          <FieldError errors={errorsOf(field.state.meta.errors)} />
        </Field>
      )}
    </form.Field>
  );

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger render={<Button />}>
        <PlusIcon /> New lead
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>New lead</DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            form.handleSubmit();
          }}
        >
          {text("company", "Company")}
          <div className="grid gap-4 sm:grid-cols-2">
            {text("contactName", "Contact name")}
            {text("contactEmail", "Contact email", { type: "email" })}
            {text("estimatedValue", "Estimated fee", { type: "number", inputMode: "numeric" })}
            {text("owner", "Owner (blank for you)")}
          </div>
          <form.Field name="notes">
            {(field) => (
              <Field>
                <FieldLabel htmlFor="lead-notes">Notes</FieldLabel>
                <Textarea
                  id="lead-notes"
                  rows={3}
                  value={field.state.value}
                  onChange={(e) => field.handleChange(e.target.value)}
                />
              </Field>
            )}
          </form.Field>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <form.Subscribe selector={(s) => [s.isSubmitting, s.values.company] as const}>
              {([submitting, company]) => (
                <Button type="submit" disabled={submitting || !company}>
                  Open lead
                </Button>
              )}
            </form.Subscribe>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
