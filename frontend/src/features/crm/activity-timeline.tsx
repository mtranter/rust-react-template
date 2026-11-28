import {
  deleteCrmActivitiesByIdMutation,
  getCrmActivitiesOptions,
  getCrmActivitiesQueryKey,
} from "@/api/@tanstack/react-query.gen";
import type { CrmActivityKindDto, CrmActivityResponse, CrmSubjectDto } from "@/api/types.gen";
import { Badge } from "@/components/ui/badge";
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
        <p className="text-muted-foreground">Nothing logged yet.</p>
      ) : (
        <ol className="divide-y rounded-lg border">
          {items.map((a) => (
            <ActivityRow key={a.id} activity={a} showSubject={!subject} />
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
    <li className="flex gap-3 p-3">
      <Icon className="mt-0.5 size-4 shrink-0 text-muted-foreground" aria-hidden />
      <div className="min-w-0 flex-1 space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-medium">{activity.summary}</span>
          <Badge variant="secondary">{activityKindLabels[activity.kind]}</Badge>
        </div>
        <div className="text-sm text-muted-foreground">
          {showSubject && (
            <>
              {subjectKindLabels[activity.subject.kind]}: {subjectName(activity.subject)} ·{" "}
            </>
          )}
          <time dateTime={activity.occurredAt}>{formatDateTime(activity.occurredAt)}</time>
        </div>
        {activity.body && <p className="whitespace-pre-wrap text-sm">{activity.body}</p>}
      </div>
      <Button
        variant="ghost"
        size="icon-sm"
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
