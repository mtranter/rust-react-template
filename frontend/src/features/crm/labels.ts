import type {
  CrmActivityKindDto,
  CrmDueDto,
  CrmLeadStageDto,
  CrmSubjectKindDto,
  CrmSubjectResponse,
} from "@/api/types.gen";

export const activityKindLabels: Record<CrmActivityKindDto, string> = {
  call: "Call",
  email: "Email",
  meeting: "Meeting",
  note: "Note",
};

export const subjectKindLabels: Record<CrmSubjectKindDto, string> = {
  candidate: "Candidate",
  client: "Client",
  contact: "Contact",
};

export const stageLabels: Record<CrmLeadStageDto, string> = {
  prospect: "Prospect",
  contacted: "Contacted",
  meeting: "Meeting",
  proposal: "Proposal",
  won: "Won",
  lost: "Lost",
};

export const stages = Object.keys(stageLabels) as CrmLeadStageDto[];

export const dueLabels: Record<CrmDueDto, string> = {
  todayOrOverdue: "Due today or overdue",
  today: "Due today",
  overdue: "Overdue",
  upcoming: "Upcoming",
};

/** A subject as a person reads it: its name once crm's copy has it, its contact's client too. */
export function subjectName(subject: CrmSubjectResponse): string {
  const name = subject.name ?? `Unknown ${subjectKindLabels[subject.kind].toLowerCase()}`;
  return subject.clientName ? `${name} (${subject.clientName})` : name;
}

export function formatDate(iso: string): string {
  return new Date(iso).toLocaleDateString(undefined, { dateStyle: "medium" });
}

export function formatDateTime(iso: string): string {
  return new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** Today's date as the server reckons due dates: UTC. */
export function todayUtc(): string {
  return new Date().toISOString().slice(0, 10);
}
