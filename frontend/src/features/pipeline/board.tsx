import {
  getJobsOptions,
  getPipelineApplicationsOptions,
  getPipelineApplicationsQueryKey,
  putPipelineApplicationsByIdStageMutation,
} from "@/api/@tanstack/react-query.gen";
import type { ApplicationResponse, StageDto } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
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
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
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
  const { move, dialog } = useStageMove();
  const [dragging, setDragging] = useState<ApplicationResponse>();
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
  const items = applications.data.items;
  return (
    <div className="grid auto-cols-[minmax(10.5rem,1fr)] grid-flow-col gap-3 overflow-x-auto pb-2">
      {stages.map((stage) => (
        <StageColumn
          key={stage}
          stage={stage}
          items={items.filter((a) => a.stage === stage)}
          showJob={!jobId}
          dragging={dragging}
          onDragChange={setDragging}
          onDrop={(id) => {
            const application = items.find((a) => a.id === id);
            if (application) move(application, stage);
          }}
        />
      ))}
      {dialog}
    </div>
  );
}

const dragType = "application/x-pipeline-application";

function StageColumn({
  stage,
  items,
  showJob,
  dragging,
  onDragChange,
  onDrop,
}: {
  stage: StageDto;
  items: ApplicationResponse[];
  showJob: boolean;
  dragging?: ApplicationResponse;
  onDragChange: (application: ApplicationResponse | undefined) => void;
  onDrop: (applicationId: string) => void;
}) {
  const [over, setOver] = useState(false);
  const accepts = dragging != null && dragging.stage !== stage;
  return (
    <section
      aria-label={stageLabels[stage]}
      className={cn(
        "space-y-2 rounded-lg bg-muted/50 p-2 transition-colors",
        accepts && "outline-2 outline-dashed outline-border",
        accepts && over && "bg-primary/10 outline-primary",
      )}
      onDragOver={(e) => {
        if (!accepts || !e.dataTransfer.types.includes(dragType)) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = "move";
        setOver(true);
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        onDragChange(undefined);
        const id = e.dataTransfer.getData(dragType);
        if (id) onDrop(id);
      }}
    >
      <h2 className="flex items-baseline justify-between px-1 text-sm font-medium">
        {stageLabels[stage]} <span className="text-muted-foreground">{items.length}</span>
      </h2>
      {items.map((application) => (
        <ApplicationCard
          key={application.id}
          application={application}
          showJob={showJob}
          dragged={dragging?.id === application.id}
          onDragChange={onDragChange}
        />
      ))}
    </section>
  );
}

/** One candidate's applications, each with its job, stage and the control to move it. */
export function CandidateApplications({ candidateId }: { candidateId: string }) {
  const applications = useQuery(
    getPipelineApplicationsOptions({
      query: { limit: 100, candidateId, sort: ["-stageChangedAt"] },
    }),
  );
  if (applications.isError)
    return (
      <p role="alert" className="text-destructive text-sm">
        Failed to load this candidate's applications.
      </p>
    );
  if (applications.isPending) return <p className="text-muted-foreground text-sm">Loading…</p>;
  if (applications.data.items.length === 0)
    return (
      <EmptySection>
        Not put forward for any job yet. Put them forward to start their pipeline.
      </EmptySection>
    );
  return (
    <ul className="divide-y rounded-lg border bg-card" aria-label="Applications">
      {applications.data.items.map((application) => (
        <li key={application.id} className="flex flex-wrap items-center gap-4 p-3">
          <div className="min-w-0 flex-1 space-y-1.5">
            <Link
              to="/recruitment/jobs/$job"
              params={{ job: application.jobId }}
              className="font-medium text-sm hover:underline"
            >
              {application.jobTitle ?? "Unknown job"}
            </Link>
            <StageProgress stage={application.stage} />
            <p className="text-muted-foreground text-xs">
              {stageLabels[application.stage]} for {sinceText(application.stageChangedAt)}
              {application.salary != null && <> · {formatSalary(application.salary)}</>}
            </p>
          </div>
          <div className="w-40">
            <StageControl application={application} />
          </div>
        </li>
      ))}
    </ul>
  );
}

/** How long ago, in days as a recruiter counts time in a stage. */
function sinceText(iso: string): string {
  const days = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000);
  return days <= 0 ? "less than a day" : days === 1 ? "1 day" : `${days} days`;
}

function ApplicationCard({
  application,
  showJob,
  dragged,
  onDragChange,
}: {
  application: ApplicationResponse;
  showJob: boolean;
  dragged: boolean;
  onDragChange: (application: ApplicationResponse | undefined) => void;
}) {
  const candidate = application.candidateName ?? "Unknown candidate";
  const draggable = application.stage !== "placed";
  return (
    <Card
      size="sm"
      draggable={draggable}
      className={cn(draggable && "cursor-grab active:cursor-grabbing", dragged && "opacity-50")}
      onDragStart={(e) => {
        e.dataTransfer.setData(dragType, application.id);
        e.dataTransfer.effectAllowed = "move";
        onDragChange(application);
      }}
      onDragEnd={() => onDragChange(undefined)}
    >
      <CardHeader>
        <CardTitle>
          <Link
            to="/recruitment/candidates/$candidate"
            params={{ candidate: application.candidateId }}
            className="hover:underline"
          >
            {candidate}
          </Link>
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-2 text-sm">
        {showJob && (
          <Link
            to="/recruitment/jobs/$job"
            params={{ job: application.jobId }}
            className="block text-muted-foreground hover:underline"
          >
            {application.jobTitle ?? "Unknown job"}
          </Link>
        )}
        {application.salary != null && <p>{formatSalary(application.salary)}</p>}
        <p className="text-muted-foreground text-xs">
          In stage {sinceText(application.stageChangedAt)}
        </p>
        <StageControl application={application} />
      </CardContent>
    </Card>
  );
}

/**
 * Moving applications between stages, asking first for the salary an offer needs.
 * The board's drops and each card's select share it, so both ask and report alike.
 */
function useStageMove() {
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState<{ application: ApplicationResponse; stage: StageDto }>();
  const mutation = useMutation({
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
  const send = (application: ApplicationResponse, stage: StageDto, salary?: number) =>
    mutation.mutateAsync({
      path: { id: application.id },
      headers: ifMatch(application.version),
      body: { stage, salary },
    });
  const move = (application: ApplicationResponse, stage: StageDto) => {
    if (stage === application.stage || application.stage === "placed") return;
    if (stage === "offer" || (needsSalary(stage) && application.salary == null))
      setAsking({ application, stage });
    else void send(application, stage).catch(() => {});
  };
  const dialog = asking && (
    <SalaryDialog
      stage={asking.stage}
      candidate={asking.application.candidateName ?? "Unknown candidate"}
      initial={asking.application.salary}
      onClose={() => setAsking(undefined)}
      onSave={(salary) => send(asking.application, asking.stage, salary)}
    />
  );
  return { move, dialog, isPending: mutation.isPending };
}

/** The application's stage, as a select that moves it (asking the salary an offer needs). */
function StageControl({ application }: { application: ApplicationResponse }) {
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

/** Applications sitting at one stage, longest waiting first: offers out, say. */
export function ApplicationsAtStage({ stage, empty }: { stage: StageDto; empty: string }) {
  const applications = useQuery(
    getPipelineApplicationsOptions({ query: { limit: 20, stage, sort: ["stageChangedAt"] } }),
  );
  if (applications.isError)
    return (
      <p role="alert" className="text-destructive text-sm">
        Failed to load the pipeline.
      </p>
    );
  if (applications.isPending) return <p className="text-muted-foreground text-sm">Loading…</p>;
  if (applications.data.items.length === 0) return <EmptySection>{empty}</EmptySection>;
  return (
    <ul className="divide-y rounded-lg border bg-card" aria-label={stageLabels[stage]}>
      {applications.data.items.map((application) => (
        <li key={application.id} className="flex flex-wrap items-center gap-3 p-3">
          <div className="min-w-0 flex-1">
            <Link
              to="/recruitment/candidates/$candidate"
              params={{ candidate: application.candidateId }}
              className="font-medium hover:underline"
            >
              {application.candidateName ?? "Unknown candidate"}
            </Link>
            <p className="text-muted-foreground text-xs">
              <Link
                to="/recruitment/jobs/$job"
                params={{ job: application.jobId }}
                className="hover:underline"
              >
                {application.jobTitle ?? "Unknown job"}
              </Link>
              {application.salary != null && <> · {formatSalary(application.salary)}</>} ·{" "}
              {sinceText(application.stageChangedAt)}
            </p>
          </div>
          <div className="w-36">
            <StageControl application={application} />
          </div>
        </li>
      ))}
    </ul>
  );
}

/** How far an application has come, one segment per stage up to placed; a rejection shows red. */
function StageProgress({ stage }: { stage: StageDto }) {
  const steps = stages.filter((s) => s !== "rejected");
  const reached = stage === "rejected" ? -1 : steps.indexOf(stage);
  return (
    <div className="flex max-w-64 gap-1" aria-hidden>
      {steps.map((step, i) => (
        <span
          key={step}
          className={cn(
            "h-1 flex-1 rounded-full",
            stage === "rejected"
              ? "bg-destructive/30"
              : i <= reached
                ? stage === "placed"
                  ? "bg-success"
                  : "bg-primary"
                : "bg-muted",
          )}
        />
      ))}
    </div>
  );
}
