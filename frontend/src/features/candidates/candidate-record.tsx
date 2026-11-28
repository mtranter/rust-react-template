import { getCandidatesByIdOptions } from "@/api/@tanstack/react-query.gen";
import type { CandidateResponse } from "@/api/types.gen";
import { Facts } from "@/components/record-section";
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
      {[
        seniorityLabels[candidate.seniority],
        candidate.location,
        remoteLabels[candidate.remotePreference],
      ]
        .filter(Boolean)
        .join(" · ")}
    </span>
  );
}

export function CandidateFacts({ candidate }: { candidate: CandidateResponse }) {
  return (
    <div className="space-y-4">
      <Facts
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
          [
            "Added",
            new Date(candidate.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" }),
          ],
        ]}
      />
      {candidate.skills.length > 0 && (
        <div className="flex flex-wrap gap-1" aria-label="Skills">
          {candidate.skills.map((skill) => (
            <Badge key={skill} variant="secondary">
              {skill}
            </Badge>
          ))}
        </div>
      )}
      {candidate.notes && <p className="whitespace-pre-wrap text-sm">{candidate.notes}</p>}
    </div>
  );
}
