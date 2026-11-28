import type { PlacementResponse, RevenueReportResponse } from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's Placements area. Like scenarios.ts, run by Node's type stripping: so only
// package imports, and types from `@/`.

const placements: PlacementResponse[] = (
  [
    [
      "Ada Lovelace",
      "Senior Rust Engineer",
      "Acme",
      95_000,
      2000,
      "2026-11-12",
      "2026-12-01",
      "started",
    ],
    ["Grace Hopper", "Frontend Developer", "Globex", 70_000, 1500, "2026-11-03", null, "placed"],
    [
      "Alan Turing",
      "Data Engineer",
      "Acme",
      82_000,
      2000,
      "2026-10-20",
      "2026-11-01",
      "fell_through",
    ],
  ] as const
).map(
  (
    [candidateName, jobTitle, clientName, salary, feeBasisPoints, placedOn, startDate, status],
    i,
  ) => ({
    id: `00000009-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
    applicationId: `00000007-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
    candidateId: `00000004-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
    candidateName,
    jobId: `00000005-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
    jobTitle,
    clientId: `00000003-0001-0000-0000-${clientName === "Acme" ? "000000000001" : "000000000002"}`,
    clientName,
    salary,
    feeBasisPoints,
    fee: Math.floor((salary * feeBasisPoints) / 10_000),
    placedOn,
    startDate: startDate ?? undefined,
    guaranteeDays: 90,
    guaranteeEndsOn: startDate
      ? startDate === "2026-12-01"
        ? "2027-03-01"
        : "2027-01-30"
      : undefined,
    status,
    createdAt: `${placedOn}T10:00:00Z`,
    version: "1",
  }),
);

const revenue: RevenueReportResponse = {
  placements: 2,
  revenue: 29_500,
  byMonth: [{ month: "2026-11", placements: 2, revenue: 29_500 }],
  byClient: [
    { clientId: placements[0].clientId, clientName: "Acme", placements: 1, revenue: 19_000 },
    { clientId: placements[1].clientId, clientName: "Globex", placements: 1, revenue: 10_500 },
  ],
};

const handlers = [
  http.get("*/api/placements", () =>
    HttpResponse.json({ items: placements, total: placements.length, limit: 20, offset: 0 }),
  ),
  http.get("*/api/placements/revenue", () => HttpResponse.json(revenue)),
  http.get("*/api/clients", () =>
    HttpResponse.json({ items: [], total: 0, limit: 100, offset: 0 }),
  ),
];

export const placementsScenarios: Scenario[] = [
  {
    name: "placements",
    route: "/recruitment/placements",
    handlers,
    shows: (page) => page.getByRole("main"),
  },
  {
    name: "placements-update",
    route: "/recruitment/placements",
    handlers,
    steps: async (page) => {
      await page.getByRole("button", { name: "Update the placement of Grace Hopper" }).click();
    },
    shows: (page) => page.getByRole("dialog"),
  },
];
