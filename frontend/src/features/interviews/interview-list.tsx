import { getInterviewsOptions } from "@/api/@tanstack/react-query.gen";
import type { InterviewResponse } from "@/api/types.gen";
import { Badge } from "@/components/ui/badge";
import { isUnavailable } from "@/lib/api-errors";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import {
  CancelInterviewButton,
  RecordOutcomeDialog,
  RescheduleInterviewDialog,
} from "./interview-dialogs";
import {
  kindLabels,
  outcomeLabels,
  outcomeVariants,
  statusLabels,
  statusVariants,
  when,
} from "./labels";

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
  if (interviews.data.items.length === 0)
    return <p className="text-muted-foreground text-sm">{empty}</p>;
  return (
    <ul className="divide-y rounded-lg border" aria-label="Interviews">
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
    <li className="flex flex-wrap items-center gap-3 p-3">
      <div className="min-w-0 flex-1 space-y-0.5">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-medium">
            {when(interview.scheduledAt)} · {kindLabels[interview.kind]}
          </span>
          {outcome ? (
            <Badge variant={outcomeVariants[outcome]}>{outcomeLabels[outcome]}</Badge>
          ) : (
            status !== "scheduled" && (
              <Badge variant={statusVariants[status]}>{statusLabels[status]}</Badge>
            )
          )}
        </div>
        <p className="text-muted-foreground text-sm">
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
