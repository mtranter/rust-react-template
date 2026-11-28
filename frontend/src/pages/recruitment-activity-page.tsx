import { Page } from "@/components/page";
import { ActivityTimeline, LogActivityDialog } from "@/features/crm";
import { getRouteApi } from "@tanstack/react-router";

const route = getRouteApi("/app/recruitment/activity");

export function RecruitmentActivityPage() {
  const { page = 1 } = route.useSearch();
  const navigate = route.useNavigate();
  return (
    <Page
      title="Activity"
      description="Calls, emails, meetings and notes with candidates, clients and their contacts."
      actions={<LogActivityDialog />}
    >
      <ActivityTimeline
        page={page}
        onPage={(next) => navigate({ search: { page: next > 1 ? next : undefined } })}
      />
    </Page>
  );
}
