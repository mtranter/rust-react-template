import type { CandidateResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's Candidates area. Like scenarios.ts, run by Node's type stripping: so only
// package imports, and types from `@/`.

const pool: CandidateResponse[] = [
  [
    "Ada Lovelace",
    ["Rust", "PostgreSQL", "Kafka"],
    "senior",
    "London, UK",
    "remote",
    95000,
    "active",
  ],
  [
    "Grace Hopper",
    ["TypeScript", "React", "Node.js"],
    "lead",
    "Berlin",
    "hybrid",
    110000,
    "passive",
  ],
  ["Linus Pauling", ["Python", "Django"], "junior", "Manchester, UK", "onsite", 40000, "active"],
  ["Alan Turing", ["Go", "Kubernetes"], "principal", "Cambridge, UK", "remote", 150000, "placed"],
].map(([name, skills, seniority, location, remotePreference, salaryExpectation, status], i) => ({
  id: `00000000-0000-0000-0004-${String(i + 1).padStart(12, "0")}`,
  name: name as string,
  email: `${(name as string).split(" ")[0].toLowerCase()}@example.com`,
  skills: skills as string[],
  seniority: seniority as CandidateResponse["seniority"],
  location: location as string,
  remotePreference: remotePreference as CandidateResponse["remotePreference"],
  salaryExpectation: salaryExpectation as number,
  status: status as CandidateResponse["status"],
  notes: "",
  createdAt: new Date(Date.UTC(2026, 10, 20 - i)).toISOString(),
  version: "1",
}));

const list = http.get("*/api/candidates", () =>
  HttpResponse.json({ items: pool, total: pool.length, limit: 20, offset: 0 }),
);

export const candidatesScenarios: Scenario[] = [
  {
    name: "candidates",
    route: "/recruitment/candidates",
    handlers: [list],
    shows: (page) => page.getByRole("cell", { name: "Ada Lovelace" }),
  },
  {
    name: "candidates-add",
    route: "/recruitment/candidates",
    handlers: [list],
    steps: async (page) => {
      await page.getByRole("button", { name: "Add candidate" }).click();
    },
    shows: (page) => page.getByRole("dialog", { name: "Add candidate" }),
  },
];
