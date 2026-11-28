import type {
  ApplicationResponse,
  CandidateResponse,
  ClientResponse,
  CrmActivityResponse,
  CrmTaskResponse,
  InterviewResponse,
  JobResponse,
} from "@/api";
import { http, HttpResponse } from "msw";
import type { Scenario } from "./scenarios.ts";

// The recruitment app's desk and records (a candidate, a job, a client), over one consistent set
// of people, jobs and clients. Like scenarios.ts, run by Node's type stripping: so only package
// imports, and types from `@/`.

const page = <T>(items: T[]) => ({ items, total: items.length, limit: 20, offset: 0 });
const day = (offset: number, hour = 9) => {
  const d = new Date();
  d.setUTCDate(d.getUTCDate() + offset);
  d.setUTCHours(hour, 0, 0, 0);
  return d.toISOString();
};

const acme: ClientResponse = {
  id: "00000003-0001-0000-0000-000000000001",
  name: "Acme Fintech",
  industry: "Financial services",
  website: "https://acme.example.com",
  feeBasisPoints: 2000,
  status: "active",
  owner: "alice",
  notes: "Prefers candidates who have shipped payment systems.",
  contacts: [
    { id: "c1", name: "Fiona Hiring", title: "Head of Talent", email: "fiona@acme.example.com" },
    { id: "c2", name: "Raj Patel", title: "CTO", phone: "+44 20 7946 0000" },
  ],
  createdAt: day(-90),
  version: "1",
};

const job = (n: number, title: string, status: JobResponse["status"], min: number, max: number) =>
  ({
    id: `00000005-0001-0000-0000-00000000000${n}`,
    clientId: acme.id,
    clientName: acme.name,
    title,
    description:
      n === 1
        ? "Own the settlement engine: Rust services on PostgreSQL and Kafka, handling a few million payments a day."
        : "",
    requiredSkills: n === 1 ? ["Rust", "PostgreSQL", "Kafka"] : ["TypeScript", "React"],
    salaryMin: min,
    salaryMax: max,
    location: "London",
    workplace: "hybrid",
    status,
    createdAt: day(-30 + n),
    version: "1",
  }) satisfies JobResponse;
const jobs = [
  job(1, "Senior Rust Engineer", "open", 90000, 120000),
  job(2, "Frontend Developer", "open", 60000, 75000),
  job(3, "Data Engineer", "filled", 70000, 85000),
];

const ada: CandidateResponse = {
  id: "00000004-0001-0000-0000-000000000001",
  name: "Ada Lovelace",
  email: "ada@example.com",
  skills: ["Rust", "PostgreSQL", "Kafka"],
  seniority: "senior",
  location: "London",
  remotePreference: "hybrid",
  salaryExpectation: 95000,
  status: "active",
  notes: "Wants a team that writes design docs. Notice period: one month.",
  createdAt: day(-20),
  version: "1",
};

const applications: ApplicationResponse[] = (
  [
    ["Ada Lovelace", 0, "interviewing", null, -3],
    ["Grace Hopper", 0, "sourced", null, -1],
    ["Barbara Liskov", 0, "submitted", null, -6],
    ["Alan Turing", 1, "offer", 70000, -4],
    ["Edsger Dijkstra", 0, "offer", 115000, -2],
    ["Katherine Johnson", 2, "placed", 82000, -12],
    ["Linus Torvalds", 0, "rejected", null, -8],
    ["Ada Lovelace", 1, "screened", null, -5],
  ] as const
).map(([candidateName, j, stage, salary, changed], i) => ({
  id: `00000007-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  candidateId:
    candidateName === "Ada Lovelace"
      ? ada.id
      : `00000004-0001-0000-0000-${String(i + 10).padStart(12, "0")}`,
  candidateName,
  jobId: jobs[j].id,
  jobTitle: jobs[j].title,
  stage,
  salary: salary ?? undefined,
  createdAt: day(changed - 5),
  stageChangedAt: day(changed),
  version: "1",
}));

const interviews: InterviewResponse[] = (
  [
    [0, "technical", 1, 10, "scheduled"],
    [2, "phone", 2, 14, "scheduled"],
    [3, "final", -1, 11, "scheduled"],
    [0, "phone", -6, 9, "completed"],
  ] as const
).map(([a, kind, at, hour, status], i) => ({
  id: `00000008-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  applicationId: applications[a].id,
  candidateId: applications[a].candidateId,
  candidateName: applications[a].candidateName,
  jobId: applications[a].jobId,
  jobTitle: applications[a].jobTitle,
  kind,
  scheduledAt: day(at, hour),
  durationMinutes: 60,
  interviewers: ["Raj Patel", "Tech lead"],
  location: "",
  status,
  outcome: status === "completed" ? "passed" : undefined,
  feedback: "",
  createdAt: day(-10),
  version: "1",
}));

const tasks: CrmTaskResponse[] = (
  [
    ["Send Ada the Frontend Developer spec", -2, "candidate", ada.id, ada.name],
    ["Chase Acme for feedback on Barbara", 0, "client", acme.id, acme.name],
    ["Ask Ada for references", 3, "candidate", ada.id, ada.name],
  ] as const
).map(([title, due, kind, id, name], i) => ({
  id: `00000009-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  title,
  notes: "",
  dueOn: day(due).slice(0, 10),
  owner: "alice",
  done: false,
  subject: { kind, id, name },
  createdAt: day(-7),
  version: "1",
}));

const activities: CrmActivityResponse[] = (
  [
    [
      "call",
      "Debrief after the phone screen: keen, wants hybrid",
      "candidate",
      ada.id,
      ada.name,
      -6,
    ],
    ["email", "Sent the Senior Rust Engineer spec", "candidate", ada.id, ada.name, -9],
    ["meeting", "Quarterly hiring plan review", "client", acme.id, acme.name, -4],
  ] as const
).map(([kind, summary, subjectKind, id, name, at], i) => ({
  id: `00000006-0001-0000-0000-${String(i + 1).padStart(12, "0")}`,
  subject: { kind: subjectKind, id, name },
  kind,
  summary,
  body: "",
  occurredAt: day(at, 15),
  loggedBy: "alice",
  createdAt: day(at, 15),
  version: "1",
}));

const linus: CandidateResponse = {
  ...ada,
  id: "00000004-0001-0000-0000-000000000099",
  name: "Linus Pauling",
  email: undefined,
  skills: ["Python", "Django"],
  seniority: "junior",
  location: "Manchester, UK",
  remotePreference: "onsite",
  salaryExpectation: 40000,
  notes: "",
};

const handlers = [
  http.get("*/api/candidates/:id", ({ params }) =>
    HttpResponse.json(params.id === linus.id ? linus : ada),
  ),
  http.get("*/api/candidates", () => HttpResponse.json(page([ada]))),
  http.get("*/api/clients/:id", () => HttpResponse.json(acme)),
  http.get("*/api/clients", () => HttpResponse.json(page([acme]))),
  http.get("*/api/jobs/:id", ({ params }) =>
    HttpResponse.json(jobs.find((j) => j.id === params.id) ?? jobs[0]),
  ),
  http.get("*/api/jobs", () => HttpResponse.json(page(jobs))),
  http.get("*/api/pipeline/applications", ({ request }) => {
    const q = new URL(request.url).searchParams;
    return HttpResponse.json(
      page(
        applications.filter(
          (a) =>
            (!q.get("stage") || a.stage === q.get("stage")) &&
            (!q.get("jobId") || a.jobId === q.get("jobId")) &&
            (!q.get("candidateId") || a.candidateId === q.get("candidateId")),
        ),
      ),
    );
  }),
  http.get("*/api/interviews", ({ request }) => {
    const q = new URL(request.url).searchParams;
    const from = q.get("from");
    const to = q.get("to");
    return HttpResponse.json(
      page(
        interviews
          .filter(
            (i) =>
              (!q.get("status") || i.status === q.get("status")) &&
              (!q.get("candidateId") || i.candidateId === q.get("candidateId")) &&
              (!q.get("jobId") || i.jobId === q.get("jobId")) &&
              (!from || i.scheduledAt >= from) &&
              (!to || i.scheduledAt < to),
          )
          .sort((a, b) => a.scheduledAt.localeCompare(b.scheduledAt)),
      ),
    );
  }),
  http.get("*/api/crm/tasks/mine", () =>
    HttpResponse.json(page(tasks.filter((t) => t.dueOn <= day(0).slice(0, 10)))),
  ),
  http.get("*/api/crm/tasks", ({ request }) => {
    const id = new URL(request.url).searchParams.get("subjectId");
    return HttpResponse.json(page(tasks.filter((t) => !id || t.subject?.id === id)));
  }),
  http.get("*/api/crm/activities", ({ request }) => {
    const q = new URL(request.url).searchParams;
    const id = q.get("subjectId") ?? q.get("clientId");
    return HttpResponse.json(page(activities.filter((a) => !id || a.subject.id === id)));
  }),
];

export const recruitmentScenarios: Scenario[] = [
  {
    name: "recruitment-today",
    route: "/recruitment",
    handlers,
    shows: (page) => page.getByRole("region", { name: "Offers out" }).getByText("Alan Turing"),
  },
  {
    name: "recruitment-candidate",
    route: `/recruitment/candidates/${ada.id}`,
    handlers,
    shows: (page) =>
      page.getByRole("region", { name: "History" }).getByText("Sent the Senior Rust Engineer spec"),
  },
  {
    name: "recruitment-job",
    route: `/recruitment/jobs/${jobs[0].id}`,
    handlers,
    shows: (page) => page.getByRole("region", { name: "Offer" }).getByText("Edsger Dijkstra"),
  },
  {
    name: "recruitment-client",
    route: `/recruitment/clients/${acme.id}`,
    handlers,
    shows: (page) => page.getByRole("region", { name: "Jobs" }).getByText("Frontend Developer"),
  },
  {
    name: "recruitment-candidate-schedule",
    route: `/recruitment/candidates/${ada.id}`,
    handlers,
    steps: async (page) => {
      await page.getByRole("button", { name: "Schedule interview" }).click();
      await page
        .getByRole("dialog")
        .getByRole("option", { name: "Frontend Developer" })
        .waitFor({ state: "attached" });
    },
    shows: (page) => page.getByRole("dialog").getByLabel("Job"),
  },
  {
    name: "recruitment-candidate-new",
    route: `/recruitment/candidates/${linus.id}`,
    handlers,
    shows: (page) => page.getByRole("region", { name: "History" }).getByText("Nothing logged yet."),
  },
];
