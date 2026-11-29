import { getPipelineApplicationsOptions } from "@/api/@tanstack/react-query.gen";
import type { ApplicationResponse } from "@/api/types.gen";
import { Kanban } from "@/components/kanban";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { isUnavailable } from "@/lib/api-errors";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { formatSalary, sinceText, stageLabels, stages } from "./labels";
import { StageControl } from "./stage-control";
import { useStageMove } from "./use-stage-move";

/** Applications as a board, a column per stage, for one job or every job. */
export function PipelineBoard({ jobId }: { jobId?: string }) {
  const { move, dialog } = useStageMove();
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
    <>
      <Kanban
        columns={stages.map((stage) => ({ id: stage, label: stageLabels[stage] }))}
        items={applications.data.items}
        columnOf={(a) => a.stage}
        itemKey={(a) => a.id}
        canDrag={(a) => a.stage !== "placed"}
        onMove={move}
        renderItem={(application) => <ApplicationCard application={application} showJob={!jobId} />}
      />
      {dialog}
    </>
  );
}

function ApplicationCard({
  application,
  showJob,
}: {
  application: ApplicationResponse;
  showJob: boolean;
}) {
  const candidate = application.candidateName ?? "Unknown candidate";
  return (
    <Card size="sm">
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
