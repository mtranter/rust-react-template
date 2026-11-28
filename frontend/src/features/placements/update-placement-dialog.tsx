import {
  getPlacementsByIdOptions,
  getPlacementsQueryKey,
  getPlacementsRevenueQueryKey,
  putPlacementsByIdMutation,
} from "@/api/@tanstack/react-query.gen";
import type { PlacementResponse, PlacementStatusDto } from "@/api/types.gen";
import { ChangedMeanwhileAlert } from "@/components/changed-meanwhile-alert";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed, submitErrors } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useForm } from "@tanstack/react-form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { PencilIcon } from "lucide-react";
import { useState } from "react";
import { amount, percent, statusLabels } from "./labels";

const formFields = ["startDate", "guaranteeDays", "status"] as const;

function who(placement: PlacementResponse) {
  return placement.candidateName ?? "this candidate";
}

function errorsOf(errors: unknown[]) {
  return errors.map((message) => ({ message: String(message) }));
}

export function UpdatePlacementDialog({ placement }: { placement: PlacementResponse }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Update the placement of ${who(placement)}`}
          />
        }
      >
        <PencilIcon />
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Update placement</DialogTitle>
          <DialogDescription>
            {who(placement)} at {placement.clientName ?? "an unknown client"}: salary{" "}
            {amount(placement.salary)}, fee {amount(placement.fee)} (
            {percent(placement.feeBasisPoints)}), fixed when placed.
          </DialogDescription>
        </DialogHeader>
        <UpdatePlacementForm placement={placement} onSaved={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

function UpdatePlacementForm({
  placement,
  onSaved,
}: { placement: PlacementResponse; onSaved: () => void }) {
  const queryClient = useQueryClient();
  const [version, setVersion] = useState(placement.version);
  const [changedMeanwhile, setChangedMeanwhile] = useState(false);
  const update = useMutation({
    ...putPlacementsByIdMutation(),
    meta: { formFields, reports: ["precondition_failed"] },
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: getPlacementsRevenueQueryKey() });
      return queryClient.invalidateQueries({ queryKey: getPlacementsQueryKey() });
    },
  });
  const reload = async () => {
    void queryClient.invalidateQueries({ queryKey: getPlacementsQueryKey() });
    try {
      const latest = await queryClient.fetchQuery(
        getPlacementsByIdOptions({ path: { id: placement.id } }),
      );
      setVersion(latest.version);
      setChangedMeanwhile(true);
    } catch (error) {
      toast.add({ type: "error", title: "Couldn't reload", description: errorMessage(error) });
    }
  };
  const form = useForm({
    defaultValues: {
      startDate: placement.startDate ?? "",
      guaranteeDays: String(placement.guaranteeDays),
      status: placement.status,
    },
    validators: {
      onSubmitAsync: async ({ value }) => {
        setChangedMeanwhile(false);
        const days = Number(value.guaranteeDays);
        try {
          await update.mutateAsync({
            path: { id: placement.id },
            headers: ifMatch(version),
            body: {
              startDate: value.startDate || undefined,
              guaranteeDays: Number.isFinite(days) && days >= 0 ? Math.round(days) : 0,
              status: value.status,
            },
          });
        } catch (error) {
          if (isPreconditionFailed(error)) await reload();
          return submitErrors(error);
        }
      },
    },
    onSubmit: () => {
      toast.add({ type: "success", title: "Placement updated" });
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
      {changedMeanwhile && <ChangedMeanwhileAlert retry="save" subject="placement" />}
      <form.Field name="startDate">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="placement-start-date">Start date</FieldLabel>
            <Input
              id="placement-start-date"
              type="date"
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-describedby="placement-start-date-error"
            />
            <FieldError
              id="placement-start-date-error"
              errors={errorsOf(field.state.meta.errors)}
            />
          </Field>
        )}
      </form.Field>
      <form.Field name="guaranteeDays">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="placement-guarantee-days">Guarantee (days)</FieldLabel>
            <Input
              id="placement-guarantee-days"
              type="number"
              min={0}
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value)}
              aria-describedby="placement-guarantee-days-error"
            />
            <FieldError
              id="placement-guarantee-days-error"
              errors={errorsOf(field.state.meta.errors)}
            />
          </Field>
        )}
      </form.Field>
      <form.Field name="status">
        {(field) => (
          <Field data-invalid={field.state.meta.errors.length > 0}>
            <FieldLabel htmlFor="placement-status">Status</FieldLabel>
            <NativeSelect
              id="placement-status"
              className="w-full"
              value={field.state.value}
              onChange={(e) => field.handleChange(e.target.value as PlacementStatusDto)}
            >
              {(Object.entries(statusLabels) as [PlacementStatusDto, string][]).map(([v, t]) => (
                <NativeSelectOption key={v} value={v}>
                  {t}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            <FieldError errors={errorsOf(field.state.meta.errors)} />
          </Field>
        )}
      </form.Field>
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <form.Subscribe selector={(state) => state.isSubmitting}>
          {(isSubmitting) => (
            <Button type="submit" disabled={isSubmitting}>
              Save
            </Button>
          )}
        </form.Subscribe>
      </DialogFooter>
    </form>
  );
}
