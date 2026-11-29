import { getPipelineApplicationsOptions } from "@/api/@tanstack/react-query.gen";
import type { StageDto } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { formatSalary, sinceText, stageLabels, stages } from "./labels";
import { StageControl } from "./stage-control";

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
