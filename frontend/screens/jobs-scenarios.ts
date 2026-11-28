import type { ClientResponse, JobResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's Jobs area. Like scenarios.ts, run by Node's type stripping: so only
// package imports, and types from `@/`.

const clients: ClientResponse[] = ["Acme Fintech", "Globex"].map((name, i) => ({
  id: `00000003-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  name,
  feeBasisPoints: 2000,
  status: "active",
  notes: "",
  contacts: [],
  createdAt: new Date(Date.UTC(2026, 10, 1 + i)).toISOString(),
  version: "1",
}));

const jobs: JobResponse[] = [
  ["Senior Rust Engineer", 0, ["Rust", "PostgreSQL"], 90000, 120000, "London", "hybrid", "open"],
  ["Frontend Developer", 1, ["TypeScript", "React"], 60000, 75000, "", "remote", "on_hold"],
  ["Data Engineer", 0, ["Python", "Kafka"], 70000, 85000, "Manchester", "onsite", "filled"],
].map(([title, client, skills, min, max, location, workplace, status], i) => ({
  id: `00000005-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  clientId: clients[client as number].id,
  clientName: clients[client as number].name,
  title: title as string,
  description: "",
  requiredSkills: skills as string[],
  salaryMin: min as number,
  salaryMax: max as number,
  location: location as string,
  workplace: workplace as JobResponse["workplace"],
  status: status as JobResponse["status"],
  createdAt: new Date(Date.UTC(2026, 10, 20 - i)).toISOString(),
  version: "1",
}));

const handlers = [
  http.get("*/api/jobs", () =>
    HttpResponse.json({ items: jobs, total: jobs.length, limit: 20, offset: 0 }),
  ),
  http.get("*/api/clients", () =>
    HttpResponse.json({ items: clients, total: clients.length, limit: 100, offset: 0 }),
  ),
];

export const jobsScenarios: Scenario[] = [
  {
    name: "jobs",
    route: "/recruitment/jobs",
    handlers,
    shows: (page) => page.getByRole("link", { name: "Senior Rust Engineer" }),
  },
  {
    name: "jobs-open",
    route: "/recruitment/jobs",
    handlers,
    steps: async (page) => {
      await page.getByRole("button", { name: "Open job" }).click();
    },
    shows: (page) => page.getByRole("dialog", { name: "Open job" }),
  },
];
