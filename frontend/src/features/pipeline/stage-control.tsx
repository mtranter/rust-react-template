import type { ApplicationResponse, StageDto } from "@/api/types.gen";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { errorMessage } from "@/lib/api-errors";
import { useState } from "react";
import { stageLabels, stages } from "./labels";
import { useStageMove } from "./use-stage-move";

/** The application's stage, as a select that moves it (asking the salary an offer needs). */
export function StageControl({ application }: { application: ApplicationResponse }) {
  const { move, dialog, isPending } = useStageMove();
  const candidate = application.candidateName ?? "Unknown candidate";
  if (application.stage === "placed") return <Badge variant="success">Placed</Badge>;
  return (
    <>
      <NativeSelect
        aria-label={`Stage of ${candidate}`}
        className="w-full"
        value={application.stage}
        disabled={isPending}
        onChange={(e) => move(application, e.target.value as StageDto)}
      >
        {stages.map((s) => (
          <NativeSelectOption key={s} value={s}>
            {stageLabels[s]}
          </NativeSelectOption>
        ))}
      </NativeSelect>
      {dialog}
    </>
  );
}

export function SalaryDialog({
  stage,
  candidate,
  initial,
  onClose,
  onSave,
}: {
  stage: StageDto;
  candidate: string;
  initial?: number | null;
  onClose: () => void;
  onSave: (salary: number) => Promise<unknown>;
}) {
  const [value, setValue] = useState(initial == null ? "" : String(initial));
  const [error, setError] = useState<string | undefined>();
  const salary = Number(value);
  const valid = value.trim() !== "" && Number.isInteger(salary) && salary > 0;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>
            {stageLabels[stage]}: {candidate}
          </DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={async (e) => {
            e.preventDefault();
            try {
              await onSave(salary);
              onClose();
            } catch (err) {
              setError(errorMessage(err));
            }
          }}
        >
          <Field data-invalid={!!error}>
            <FieldLabel htmlFor="offer-salary">Offered yearly salary</FieldLabel>
            <Input
              id="offer-salary"
              type="number"
              inputMode="numeric"
              min={1}
              value={value}
              onChange={(e) => setValue(e.target.value)}
            />
            <FieldError errors={error ? [{ message: error }] : []} />
          </Field>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
            <Button type="submit" disabled={!valid}>
              Move to {stageLabels[stage]}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
