import type { JobResponse } from "@/api/types.gen";
import { Page } from "@/components/page";
import { RecordQuery } from "@/components/record-page";
import { RecordLayout, RecordSection } from "@/components/record-section";
import { InterviewList, ScheduleInterviewDialog } from "@/features/interviews";
import { EditJobDialog, JobBrief, JobHeadline, JobSummary, useJob } from "@/features/jobs";
import { NewApplicationDialog, PipelineBoard } from "@/features/pipeline";
import { getRouteApi } from "@tanstack/react-router";

const jobRoute = getRouteApi("/app/recruitment/jobs/$job");

/** One job: its pipeline as a board, its interviews and the brief. */
export function JobPage() {
  const { job: id } = jobRoute.useParams();
  return (
    <RecordQuery query={useJob(id)} what="job">
      {(j) => <JobRecord j={j} />}
    </RecordQuery>
  );
}

function JobRecord({ j }: { j: JobResponse }) {
  return (
    <Page
      title={j.title}
      description={<JobHeadline job={j} />}
      actions={
        <>
          <EditJobDialog job={j} labelled />
          <NewApplicationDialog jobId={j.id} fixedName={j.title} />
        </>
      }
    >
      <JobSummary job={j} />
      <RecordSection title="Pipeline">
        <PipelineBoard jobId={j.id} />
      </RecordSection>
      <RecordLayout
        main={
          <RecordSection
            title="Interviews"
            actions={
              <ScheduleInterviewDialog
                scope={{ jobId: j.id, name: j.title }}
                variant="ghost"
                size="sm"
              />
            }
          >
            <InterviewList jobId={j.id} empty="No interviews for this job yet." />
          </RecordSection>
        }
        side={
          <RecordSection title="Brief">
            <JobBrief job={j} />
          </RecordSection>
        }
      />
    </Page>
  );
}
