import type { ApplicationResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's Pipeline area. Like scenarios.ts, run by Node's type stripping: so only
// package imports, and types from `@/`.

const applications: ApplicationResponse[] = [
  ["Ada Lovelace", "Senior Rust Engineer", "interviewing", null],
  ["Grace Hopper", "Senior Rust Engineer", "sourced", null],
  ["Alan Turing", "Frontend Developer", "offer", 70000],
  ["Katherine Johnson", "Data Engineer", "placed", 82000],
  ["Linus Torvalds", "Senior Rust Engineer", "rejected", null],
].map(([candidateName, jobTitle, stage, salary], i) => ({
  id: `00000007-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  candidateId: `00000004-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  candidateName: candidateName as string,
  jobId: "00000005-0001-0000-0000-000000000001",
  jobTitle: jobTitle as string,
  stage: stage as ApplicationResponse["stage"],
  salary: (salary as number | null) ?? undefined,
  createdAt: new Date(Date.UTC(2026, 10, 20 - i)).toISOString(),
  stageChangedAt: new Date(Date.UTC(2026, 10, 25 - i)).toISOString(),
  version: "1",
}));

const handlers = [
  http.get("*/api/pipeline/applications", () =>
    HttpResponse.json({ items: applications, total: applications.length, limit: 100, offset: 0 }),
  ),
  http.get("*/api/jobs", () => HttpResponse.json({ items: [], total: 0, limit: 100, offset: 0 })),
];

export const pipelineScenarios: Scenario[] = [
  {
    name: "pipeline",
    route: "/recruitment/pipeline",
    handlers,
    shows: (page) => page.getByRole("region", { name: "Interviewing" }),
  },
  {
    name: "pipeline-offer-salary",
    route: "/recruitment/pipeline",
    handlers,
    steps: async (page) => {
      await page.getByRole("combobox", { name: "Stage of Ada Lovelace" }).selectOption("offer");
    },
    shows: (page) => page.getByRole("dialog"),
  },
];
