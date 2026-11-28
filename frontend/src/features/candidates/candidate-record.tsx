import { getCandidatesByIdOptions } from "@/api/@tanstack/react-query.gen";
import type { CandidateResponse } from "@/api/types.gen";
import { RecordSummary } from "@/components/record-section";
import { Badge } from "@/components/ui/badge";
import { useQuery } from "@tanstack/react-query";
import { remoteLabels, salaryText, seniorityLabels, statusLabels, statusVariants } from "./labels";

export function useCandidate(id: string) {
  return useQuery(getCandidatesByIdOptions({ path: { id } }));
}

/** Who they are at a glance, under their name: seniority, where, and whether they're looking. */
export function CandidateHeadline({ candidate }: { candidate: CandidateResponse }) {
  return (
    <span className="flex flex-wrap items-center gap-2">
      <Badge variant={statusVariants[candidate.status]}>{statusLabels[candidate.status]}</Badge>
      {[seniorityLabels[candidate.seniority], candidate.location].filter(Boolean).join(" · ")}
    </span>
  );
}

/** What a recruiter checks first about a candidate, as the strip under their name. */
export function CandidateSummary({ candidate }: { candidate: CandidateResponse }) {
  return (
    <RecordSummary
      items={[
        [
          "Email",
          candidate.email && (
            <a href={`mailto:${candidate.email}`} className="hover:underline">
              {candidate.email}
            </a>
          ),
        ],
        ["Expects", salaryText(candidate.salaryExpectation)],
        ["Works", remoteLabels[candidate.remotePreference]],
        [
          "Skills",
          candidate.skills.length > 0 && (
            <span className="flex flex-wrap gap-1">
              {candidate.skills.map((skill) => (
                <Badge key={skill} variant="secondary">
                  {skill}
                </Badge>
              ))}
            </span>
          ),
        ],
      ]}
    />
  );
}

/** The recruiter's private notes on them, and when they were added. */
export function CandidateNotes({ candidate }: { candidate: CandidateResponse }) {
  return (
    <div className="space-y-2 text-sm">
      {candidate.notes ? (
        <p className="whitespace-pre-wrap">{candidate.notes}</p>
      ) : (
        <p className="text-muted-foreground">No notes yet: add them with Edit.</p>
      )}
      <p className="text-muted-foreground text-xs">
        Added {new Date(candidate.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" })}
      </p>
    </div>
  );
}
