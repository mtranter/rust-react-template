import type { CrmActivityResponse, CrmLeadResponse, CrmTaskResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's CRM areas: Activity, Tasks, Business development. Like scenarios.ts,
// run by Node's type stripping: so only package imports, and types from `@/`.

const page = <T>(items: T[]) => ({ items, total: items.length, limit: 20, offset: 0 });

const activities: CrmActivityResponse[] = [
  ["call", "Intro call: open to fintech roles", "candidate", "Ada Lovelace", undefined],
  ["meeting", "Quarterly hiring plan review", "contact", "Fiona Hiring", "Acme Fintech"],
  ["email", "Sent the Senior Rust Engineer spec", "candidate", "Grace Hopper", undefined],
].map(([kind, summary, subjectKind, name, clientName], i) => ({
  id: `00000006-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  subject: {
    kind: subjectKind as CrmActivityResponse["subject"]["kind"],
    id: `s-${i}`,
    name,
    clientName,
  },
  kind: kind as CrmActivityResponse["kind"],
  summary: summary as string,
  body: "",
  occurredAt: new Date(Date.UTC(2026, 10, 27 - i, 10)).toISOString(),
  loggedBy: "alice",
  createdAt: new Date(Date.UTC(2026, 10, 27 - i, 10)).toISOString(),
  version: "1",
}));

const tasks: CrmTaskResponse[] = [
  ["Send Ada the role spec", "2026-11-20"],
  ["Chase Acme for interview feedback", "2099-01-01"],
].map(([title, dueOn], i) => ({
  id: `00000006-0002-0000-0000-${String(i + 1).padStart(12, "0")}`,
  title,
  notes: "",
  dueOn,
  owner: "alice",
  done: false,
  createdAt: "2026-11-01T00:00:00Z",
  version: "1",
}));

const leads: CrmLeadResponse[] = [
  ["Globex", "prospect", 25000],
  ["Initech", "meeting", 18000],
  ["Umbrella", "proposal", 40000],
  ["Hooli", "won", 30000],
].map(([company, stage, value], i) => ({
  id: `00000006-0003-0000-0000-${String(i + 1).padStart(12, "0")}`,
  company: company as string,
  contactName: "Pat Prospect",
  stage: stage as CrmLeadResponse["stage"],
  estimatedValue: value as number,
  owner: "alice",
  notes: "",
  createdAt: "2026-11-01T00:00:00Z",
  version: "1",
}));

const handlers = [
  http.get("*/api/crm/activities", () => HttpResponse.json(page(activities))),
  http.get("*/api/crm/tasks/mine", () => HttpResponse.json(page(tasks))),
  http.get("*/api/crm/tasks", () => HttpResponse.json(page(tasks))),
  http.get("*/api/crm/leads", () => HttpResponse.json(page(leads))),
];

export const crmScenarios: Scenario[] = [
  {
    name: "crm-activity",
    route: "/recruitment/activity",
    handlers,
    shows: (page) => page.getByText("Quarterly hiring plan review"),
  },
  {
    name: "crm-log-activity",
    route: "/recruitment/activity",
    handlers,
    steps: async (page) => {
      await page.getByRole("button", { name: "Log activity" }).click();
    },
    shows: (page) => page.getByRole("dialog", { name: "Log activity" }),
  },
  {
    name: "crm-tasks",
    route: "/recruitment/tasks",
    handlers,
    shows: (page) => page.getByText("Send Ada the role spec"),
  },
  {
    name: "crm-leads",
    route: "/recruitment/leads",
    handlers,
    shows: (page) => page.getByRole("button", { name: "Convert to client" }),
  },
];
