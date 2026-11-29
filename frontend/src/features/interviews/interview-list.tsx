import { getInterviewsOptions } from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse } from "@/api/types.gen";
import { EmptySection } from "@/components/record-section";
import { Badge } from "@/components/ui/badge";
import { isUnavailable } from "@/lib/api-errors";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { cn } from "cn";
import { useState } from "react";
import { CancelInterviewButton } from "./cancel-interview-button";
import {
  kindLabels,
  outcomeLabels,
  outcomeVariants,
  statusLabels,
  statusVariants,
  when,
} from "./labels";
import { RecordOutcomeDialog } from "./record-outcome-dialog";
import { RescheduleInterviewDialog } from "./reschedule-interview-dialog";

/**
 * Interviews as a short list for a record or the desk: one candidate's or one job's, or every
 * one still to happen from now. Each names whoever the context doesn't, and acts in place.
 */
export function InterviewList({
  candidateId,
  jobId,
  upcoming,
  awaitingOutcome,
  limit = 20,
  empty = "No interviews.",
}: {
  candidateId?: string;
  jobId?: string;
  /** Only scheduled interviews from now on, soonest first. */
  upcoming?: boolean;
  /** Only scheduled interviews already past, still waiting for how they went. */
  awaitingOutcome?: boolean;
  limit?: number;
  empty?: string;
}) {
  const [now] = useState(() => new Date().toISOString());
  const interviews = useQuery(
    getInterviewsOptions({
      query: {
        candidateId,
        jobId,
        status: upcoming || awaitingOutcome ? "scheduled" : undefined,
        from: upcoming ? startOfToday() : undefined,
        to: awaitingOutcome ? now : undefined,
        sort: [upcoming ? "scheduledAt" : "-scheduledAt"],
        limit,
      },
    }),
  );
  if (interviews.isError)
    return (
      <p role="alert" className="text-destructive text-sm">
        {isUnavailable(interviews.error)
          ? "Interviews are still catching up with the pipeline. Try again in a moment."
          : "Failed to load interviews."}
      </p>
    );
  if (interviews.isPending) return <p className="text-muted-foreground text-sm">Loading…</p>;
  if (interviews.data.items.length === 0) return <EmptySection>{empty}</EmptySection>;
  return (
    <ul className="divide-y rounded-lg border bg-card" aria-label="Interviews">
      {interviews.data.items.map((interview) => (
        <InterviewRow
          key={interview.id}
          interview={interview}
          showCandidate={!candidateId}
          showJob={!jobId}
        />
      ))}
    </ul>
  );
}

function startOfToday(): string {
  const d = new Date();
  d.setHours(0, 0, 0, 0);
  return d.toISOString();
}

function InterviewRow({
  interview,
  showCandidate,
  showJob,
}: {
  interview: InterviewResponse;
  showCandidate: boolean;
  showJob: boolean;
}) {
  const { outcome, status } = interview;
  return (
    <li
      className={cn(
        "flex items-center gap-3 p-3",
        status !== "scheduled" && "text-muted-foreground",
      )}
    >
      <DateBlock iso={interview.scheduledAt} quiet={status !== "scheduled"} />
      <div className="min-w-0 flex-1 space-y-0.5">
        <div className="flex flex-wrap items-center gap-2">
          <span className={cn("font-medium text-sm", status === "scheduled" && "text-foreground")}>
            {kindLabels[interview.kind]}
          </span>
          <span className="text-muted-foreground text-xs">{timeOf(interview.scheduledAt)}</span>
          {outcome ? (
            <Badge variant={outcomeVariants[outcome]}>{outcomeLabels[outcome]}</Badge>
          ) : (
            status !== "scheduled" && (
              <Badge variant={statusVariants[status]}>{statusLabels[status]}</Badge>
            )
          )}
        </div>
        <p className="text-muted-foreground text-xs">
          {showCandidate && interview.candidateId && (
            <>
              <Link
                to="/recruitment/candidates/$candidate"
                params={{ candidate: interview.candidateId }}
                className="text-foreground hover:underline"
              >
                {interview.candidateName ?? "Unknown candidate"}
              </Link>
              {showJob && " for "}
            </>
          )}
          {showJob && interview.jobId && (
            <Link
              to="/recruitment/jobs/$job"
              params={{ job: interview.jobId }}
              className="hover:underline"
            >
              {interview.jobTitle ?? "Unknown job"}
            </Link>
          )}
          {interview.interviewers.length > 0 && <> · with {interview.interviewers.join(", ")}</>}
        </p>
      </div>
      <div className="flex">
        {status === "scheduled" && (
          <>
            <RescheduleInterviewDialog interview={interview} />
            <CancelInterviewButton interview={interview} />
          </>
        )}
        {status !== "cancelled" && <RecordOutcomeDialog interview={interview} />}
      </div>
    </li>
  );
}

/** A day as a recruiter scans a list of them: the date large, its month small above. */
function DateBlock({ iso, quiet }: { iso: string; quiet: boolean }) {
  const d = new Date(iso);
  return (
    <time
      dateTime={iso}
      title={when(iso)}
      className={cn(
        "flex w-11 shrink-0 flex-col items-center rounded-md border py-1 leading-none",
        quiet ? "bg-transparent" : "bg-background",
      )}
    >
      <span className="text-[0.65rem] text-muted-foreground">
        {d.toLocaleDateString(undefined, { month: "short" })}
      </span>
      <span className={cn("font-heading font-semibold text-lg", !quiet && "text-foreground")}>
        {d.getDate()}
      </span>
    </time>
  );
}

function timeOf(iso: string): string {
  return new Date(iso).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
}
