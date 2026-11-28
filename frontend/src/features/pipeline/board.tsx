import {
  getJobsOptions,
  getPipelineApplicationsOptions,
  getPipelineApplicationsQueryKey,
  putPipelineApplicationsByIdStageMutation,
} from "@/api/@tanstack/react-query.gen";
import type { ApplicationResponse, StageDto } from "@/api/types.gen";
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
} from "@/components/ui/dialog";
import { Field, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { toast } from "@/components/ui/toast";
import { errorMessage, isPreconditionFailed, isUnavailable } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { formatSalary, needsSalary, stageLabels, stages } from "./labels";

/** The job filter, picked from the first 100 open-or-not jobs by title. */
export function JobPicker({
  jobId,
  onChange,
}: {
  jobId?: string;
  onChange: (jobId: string | undefined) => void;
}) {
  const jobs = useQuery(getJobsOptions({ query: { limit: 100, sort: ["title"] } }));
  return (
    <Field className="max-w-sm">
      <FieldLabel htmlFor="pipeline-job">Job</FieldLabel>
      <NativeSelect
        id="pipeline-job"
        className="w-full"
        value={jobId ?? ""}
        onChange={(e) => onChange(e.target.value || undefined)}
      >
        <NativeSelectOption value="">All jobs</NativeSelectOption>
        {jobs.data?.items.map((j) => (
          <NativeSelectOption key={j.id} value={j.id}>
            {j.clientName ? `${j.title} (${j.clientName})` : j.title}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </Field>
  );
}

/** Applications as a board, a column per stage, for one job or every job. */
export function PipelineBoard({ jobId }: { jobId?: string }) {
  const applications = useQuery(
    getPipelineApplicationsOptions({ query: { limit: 100, jobId, sort: ["-stageChangedAt"] } }),
  );
  if (applications.isError)
    return (
      <p role="alert" className="text-destructive">
        {isUnavailable(applications.error)
          ? "The pipeline is still catching up with candidates and jobs. Try again shortly."
          : "Failed to load the pipeline."}
      </p>
    );
  if (applications.isPending) return <p className="text-muted-foreground">Loading…</p>;
  return (
    <div className="grid gap-3 md:grid-cols-4 xl:grid-cols-7">
      {stages.map((stage) => {
        const items = applications.data.items.filter((a) => a.stage === stage);
        return (
          <section key={stage} aria-label={stageLabels[stage]} className="space-y-2">
            <h2 className="flex items-baseline justify-between text-sm font-medium">
              {stageLabels[stage]} <span className="text-muted-foreground">{items.length}</span>
            </h2>
            {items.map((application) => (
              <ApplicationCard key={application.id} application={application} />
            ))}
          </section>
        );
      })}
    </div>
  );
}

function ApplicationCard({ application }: { application: ApplicationResponse }) {
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState<StageDto | undefined>();
  const move = useMutation({
    ...putPipelineApplicationsByIdStageMutation(),
    meta: { reports: ["precondition_failed", "validation_error"] },
    onSettled: () => queryClient.invalidateQueries({ queryKey: getPipelineApplicationsQueryKey() }),
    onError: (error) =>
      toast.add({
        type: "error",
        title: isPreconditionFailed(error)
          ? "The application changed meanwhile: reloaded, try again"
          : errorMessage(error),
      }),
  });
  const send = (stage: StageDto, salary?: number) =>
    move.mutateAsync({
      path: { id: application.id },
      headers: ifMatch(application.version),
      body: { stage, salary },
    });
  const candidate = application.candidateName ?? "Unknown candidate";
  return (
    <Card size="sm">
      <CardHeader>
        <CardTitle>{candidate}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-2 text-sm">
        <p className="text-muted-foreground">{application.jobTitle ?? "Unknown job"}</p>
        {application.salary != null && <p>{formatSalary(application.salary)}</p>}
        {application.stage === "placed" ? (
          <Badge variant="success">Placed</Badge>
        ) : (
          <NativeSelect
            aria-label={`Stage of ${candidate}`}
            className="w-full"
            value={application.stage}
            disabled={move.isPending}
            onChange={(e) => {
              const stage = e.target.value as StageDto;
              if (stage === "offer" || (needsSalary(stage) && application.salary == null))
                setAsking(stage);
              else void send(stage).catch(() => {});
            }}
          >
            {stages.map((s) => (
              <NativeSelectOption key={s} value={s}>
                {stageLabels[s]}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        )}
      </CardContent>
      {asking && (
        <SalaryDialog
          stage={asking}
          candidate={candidate}
          initial={application.salary}
          onClose={() => setAsking(undefined)}
          onSave={(salary) => send(asking, salary)}
        />
      )}
    </Card>
  );
}

function SalaryDialog({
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
