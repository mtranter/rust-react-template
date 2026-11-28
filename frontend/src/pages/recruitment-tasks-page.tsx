import { Page } from "@/components/page";
import { NewTaskDialog, TaskList, type TaskView, TaskViewPicker } from "@/features/crm";
import { getRouteApi } from "@tanstack/react-router";

const route = getRouteApi("/app/recruitment/tasks");

export function RecruitmentTasksPage() {
  const { show } = route.useSearch();
  const navigate = route.useNavigate();
  const view: TaskView =
    show === "allOpen"
      ? { mine: false, done: false }
      : show === "allDone"
        ? { mine: false, done: true }
        : { mine: true, due: show ?? "todayOrOverdue" };
  return (
    <Page
      title="Tasks"
      description="Follow-ups: what you need to do today, and what's slipped."
      actions={<NewTaskDialog />}
    >
      <div className="space-y-4">
        <TaskViewPicker
          view={view}
          onChange={(next) =>
            navigate({
              search: {
                show: next.mine
                  ? next.due === "todayOrOverdue"
                    ? undefined
                    : next.due
                  : next.done
                    ? "allDone"
                    : "allOpen",
              },
            })
          }
        />
        <TaskList view={view} />
      </div>
    </Page>
  );
}
