import { Page } from "@/components/page";
import { JobPicker, NewApplicationDialog, PipelineBoard } from "@/features/pipeline";
import { getRouteApi } from "@tanstack/react-router";

const route = getRouteApi("/app/recruitment/pipeline");

export function RecruitmentPipelinePage() {
  const { jobId } = route.useSearch();
  const navigate = route.useNavigate();
  return (
    <Page
      title="Pipeline"
      description="Every candidate put forward for a job, by stage, from sourced to placed."
      actions={<NewApplicationDialog jobId={jobId} />}
    >
      <JobPicker jobId={jobId} onChange={(next) => navigate({ search: { jobId: next } })} />
      <PipelineBoard jobId={jobId} />
    </Page>
  );
}
