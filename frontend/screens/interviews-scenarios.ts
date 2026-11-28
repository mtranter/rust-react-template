import type { InterviewResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's Interviews area. Like scenarios.ts, run by Node's type stripping: so only
// package imports, and types from `@/`.

const interviews: InterviewResponse[] = (
  [
    ["Ada Lovelace", "Senior Rust Engineer", "technical", "scheduled", null],
    ["Grace Hopper", "Senior Rust Engineer", "phone", "scheduled", null],
    ["Alan Turing", "Frontend Developer", "final", "completed", "passed"],
    ["Linus Torvalds", "Senior Rust Engineer", "video", "completed", "rejected"],
    ["Katherine Johnson", "Data Engineer", "onsite", "cancelled", null],
  ] as const
).map(([candidateName, jobTitle, kind, status, outcome], i) => ({
  id: `00000008-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  applicationId: `00000007-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  candidateId: `00000004-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  jobId: "00000005-0001-0000-0000-000000000001",
  candidateName,
  jobTitle,
  kind,
  scheduledAt: new Date(Date.UTC(2026, 11, 1 + i, 9 + i)).toISOString(),
  durationMinutes: 45,
  interviewers: ["Hiring manager", "Tech lead"],
  location: "https://meet.example/interview",
  status,
  outcome: outcome ?? undefined,
  feedback: "",
  createdAt: new Date(Date.UTC(2026, 10, 20)).toISOString(),
  version: "1",
}));

const handlers = [
  http.get("*/api/interviews", () =>
    HttpResponse.json({ items: interviews, total: interviews.length, limit: 20, offset: 0 }),
  ),
  http.get("*/api/pipeline/applications", () =>
    HttpResponse.json({ items: [], total: 0, limit: 100, offset: 0 }),
  ),
];

export const interviewsScenarios: Scenario[] = [
  {
    name: "interviews",
    route: "/recruitment/interviews",
    handlers,
    shows: (page) => page.getByRole("region", { name: "Interviews" }),
  },
  {
    name: "interviews-outcome",
    route: "/recruitment/interviews",
    handlers,
    steps: async (page) => {
      await page.getByRole("button", { name: "Record the outcome for Ada Lovelace" }).click();
    },
    shows: (page) => page.getByRole("dialog"),
  },
];
