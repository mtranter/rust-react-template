import type { CandidateStatus, RemotePreference, Seniority } from "@/api/types.gen";

export const seniorityLabels: Record<Seniority, string> = {
  junior: "Junior",
  mid: "Mid",
  senior: "Senior",
  lead: "Lead",
  principal: "Principal",
};

export const remoteLabels: Record<RemotePreference, string> = {
  onsite: "On-site",
  hybrid: "Hybrid",
  remote: "Remote",
};

export const statusLabels: Record<CandidateStatus, string> = {
  active: "Active",
  passive: "Passive",
  placed: "Placed",
  archived: "Archived",
};

export const statusVariants: Record<CandidateStatus, "success" | "info" | "secondary" | "outline"> =
  {
    active: "success",
    passive: "info",
    placed: "secondary",
    archived: "outline",
  };

export function salaryText(salary?: number) {
  return salary === undefined ? "" : salary.toLocaleString();
}
