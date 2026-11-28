import type { InterviewKindDto, InterviewOutcomeDto, InterviewStatusDto } from "@/api/types.gen";

export const kindLabels: Record<InterviewKindDto, string> = {
  phone: "Phone screen",
  video: "Video",
  onsite: "On-site",
  technical: "Technical",
  final: "Final",
};

export const statusLabels: Record<InterviewStatusDto, string> = {
  scheduled: "Scheduled",
  completed: "Completed",
  cancelled: "Cancelled",
};

export const statusVariants = {
  scheduled: "info",
  completed: "secondary",
  cancelled: "outline",
} as const satisfies Record<InterviewStatusDto, string>;

export const outcomeLabels: Record<InterviewOutcomeDto, string> = {
  passed: "Passed",
  rejected: "Rejected",
  on_hold: "On hold",
};

export const outcomeVariants = {
  passed: "success",
  rejected: "destructive",
  on_hold: "warning",
} as const satisfies Record<InterviewOutcomeDto, string>;

export function when(iso: string): string {
  return new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** An ISO time as a `datetime-local` input's value, in the browser's zone. */
export function localInput(iso?: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** A `datetime-local` value as RFC 3339; blank stays blank so the server names the field. */
export function fromLocalInput(value: string): string {
  if (!value) return "";
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? value : d.toISOString();
}
