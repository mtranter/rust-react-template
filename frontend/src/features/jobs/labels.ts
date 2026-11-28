import type { JobStatusDto, WorkplaceDto } from "@/api/types.gen";

export const statusLabels: Record<JobStatusDto, string> = {
  open: "Open",
  on_hold: "On hold",
  filled: "Filled",
  closed: "Closed",
};

export const statusVariants = {
  open: "success",
  on_hold: "warning",
  filled: "info",
  closed: "secondary",
} as const satisfies Record<JobStatusDto, string>;

export const workplaceLabels: Record<WorkplaceDto, string> = {
  onsite: "On-site",
  hybrid: "Hybrid",
  remote: "Remote",
};

const money = new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 });

/** The yearly band as a recruiter reads it: "60,000–75,000", "from 60,000", or blank. */
export function salaryBand(min?: number | null, max?: number | null): string {
  if (min != null && max != null) return `${money.format(min)}–${money.format(max)}`;
  if (min != null) return `from ${money.format(min)}`;
  if (max != null) return `up to ${money.format(max)}`;
  return "";
}
