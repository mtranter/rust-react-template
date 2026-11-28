import type { StageDto } from "@/api/types.gen";

export const stages = [
  "sourced",
  "screened",
  "submitted",
  "interviewing",
  "offer",
  "placed",
  "rejected",
] as const satisfies readonly StageDto[];

export const stageLabels: Record<StageDto, string> = {
  sourced: "Sourced",
  screened: "Screened",
  submitted: "Submitted",
  interviewing: "Interviewing",
  offer: "Offer",
  placed: "Placed",
  rejected: "Rejected",
};

/** An offer names its salary, and a placement keeps it. */
export function needsSalary(stage: StageDto) {
  return stage === "offer" || stage === "placed";
}

const money = new Intl.NumberFormat(undefined, { maximumFractionDigits: 0 });

export function formatSalary(salary?: number | null) {
  return salary == null ? "" : money.format(salary);
}
