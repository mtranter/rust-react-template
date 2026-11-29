import { getPipelineApplicationsOptions } from "@/api/@tanstack/react-query.gen";
import type { StageDto } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { formatSalary, sinceText, stageLabels } from "./labels";
import { StageControl } from "./stage-control";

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
