import {
  deleteCrmActivitiesByIdMutation,
  getCrmActivitiesOptions,
  getCrmActivitiesQueryKey,
} from "@/api/@tanstack/react-query.gen";
import type { CrmActivityKindDto, CrmActivityResponse, CrmSubjectDto } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
import { Button } from "@/components/ui/button";
import { toast } from "@/components/ui/toast";
import { isPreconditionFailed } from "@/lib/api-errors";
import { ifMatch } from "@/lib/if-match";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  type LucideIcon,
  MailIcon,
  NotebookPenIcon,
  PhoneIcon,
  TrashIcon,
  UsersIcon,
} from "lucide-react";
import { activityKindLabels, formatDateTime, subjectKindLabels, subjectName } from "./labels";

const kindIcon: Record<CrmActivityKindDto, LucideIcon> = {
  call: PhoneIcon,
  email: MailIcon,
  meeting: UsersIcon,
  note: NotebookPenIcon,
};

const PAGE = 20;

/** The activity timeline, newest first; `page` is 1-based. */
export function ActivityTimeline({
  page,
  onPage,
  subject,
  clientId,
}: {
  page: number;
  onPage: (page: number) => void;
  /** Only what was logged against this candidate, client or contact. */
  subject?: CrmSubjectDto;
  /** Everything logged against a client and its contacts. */
  clientId?: string;
}) {
  const activities = useQuery({
    ...getCrmActivitiesOptions({
      query: {
        limit: PAGE,
        offset: (page - 1) * PAGE,
        subjectKind: subject?.kind,
        subjectId: subject?.id,
        clientId,
      },
    }),
    placeholderData: keepPreviousData,
  });
  if (activities.isError)
    return (
      <p role="alert" className="text-destructive">
        Failed to load activity.
      </p>
    );
  if (activities.isPending) return <p className="text-muted-foreground">Loading…</p>;
  const { items } = activities.data;
  const total = activities.data.total ?? items.length;
  const pages = Math.max(1, Math.ceil(total / PAGE));
  return (
    <section className="space-y-3" aria-label="Activity timeline">
      {items.length === 0 ? (
        <EmptySection>Nothing logged yet.</EmptySection>
      ) : (
        <ol className="relative space-y-5 before:absolute before:top-2 before:bottom-2 before:left-[0.9375rem] before:w-px before:bg-border">
          {items.map((a) => (
            <ActivityRow
              key={a.id}
              activity={a}
              showSubject={!subject && !(clientId && a.subject.id === clientId)}
            />
          ))}
        </ol>
      )}
      {pages > 1 && (
        <div className="flex items-center justify-end gap-2 text-sm">
          <Button variant="outline" size="sm" disabled={page <= 1} onClick={() => onPage(page - 1)}>
            Previous
          </Button>
          <span>
            Page {page} of {pages}
          </span>
          <Button
            variant="outline"
            size="sm"
            disabled={page >= pages}
            onClick={() => onPage(page + 1)}
          >
            Next
          </Button>
        </div>
      )}
    </section>
  );
}

function ActivityRow({
  activity,
  showSubject,
}: {
  activity: CrmActivityResponse;
  showSubject: boolean;
}) {
  const Icon = kindIcon[activity.kind];
  const queryClient = useQueryClient();
  const remove = useMutation({
    ...deleteCrmActivitiesByIdMutation(),
    meta: { reports: ["precondition_failed"] },
    onSettled: () => queryClient.invalidateQueries({ queryKey: getCrmActivitiesQueryKey() }),
    onError: (error) => {
      if (isPreconditionFailed(error))
        toast.add({ type: "error", title: "It changed meanwhile: reloaded, try again" });
    },
  });
  return (
    <li className="group relative flex gap-3">
      <span
        className="relative flex size-8 shrink-0 items-center justify-center rounded-full border bg-background text-muted-foreground"
        title={activityKindLabels[activity.kind]}
      >
        <Icon className="size-4" aria-hidden />
        <span className="sr-only">{activityKindLabels[activity.kind]}</span>
      </span>
      <div className="min-w-0 flex-1 space-y-0.5 pt-1">
        <p className="font-medium text-sm">{activity.summary}</p>
        <div className="text-xs text-muted-foreground">
          {showSubject && (
            <>
              {subjectKindLabels[activity.subject.kind]}: {subjectName(activity.subject)} ·{" "}
            </>
          )}
          <time dateTime={activity.occurredAt}>{formatDateTime(activity.occurredAt)}</time>
        </div>
        {activity.body && (
          <p className="whitespace-pre-wrap pt-1 text-muted-foreground text-sm">{activity.body}</p>
        )}
      </div>
      <Button
        variant="ghost"
        size="icon-sm"
        className="text-muted-foreground opacity-0 group-focus-within:opacity-100 group-hover:opacity-100"
        aria-label={`Delete ${activity.summary}`}
        disabled={remove.isPending}
        onClick={() =>
          remove.mutate({ path: { id: activity.id }, headers: ifMatch(activity.version) })
        }
      >
        <TrashIcon />
      </Button>
    </li>
  );
}
