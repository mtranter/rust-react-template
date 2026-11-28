import type {
  ApplicationResponse,
  CandidateResponse,
  ClientResponse,
  CrmTaskResponse,
  InterviewResponse,
  JobResponse,
} from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

const ada: CandidateResponse = {
  id: "cand-1",
  name: "Ada Lovelace",
  email: "ada@example.com",
  skills: ["Rust"],
  seniority: "senior",
  location: "London",
  remotePreference: "hybrid",
  salaryExpectation: 95000,
  status: "active",
  notes: "",
  createdAt: "2026-11-01T00:00:00Z",
  version: "1",
};
const acme: ClientResponse = {
  id: "client-1",
  name: "Acme",
  industry: "Fintech",
  feeBasisPoints: 2000,
  status: "active",
  notes: "",
  contacts: [{ id: "contact-1", name: "Wile E.", title: "CTO", email: "wile@acme.test" }],
  createdAt: "2026-10-01T00:00:00Z",
  version: "1",
};
const rustJob: JobResponse = {
  id: "job-1",
  clientId: acme.id,
  clientName: acme.name,
  title: "Rust Engineer",
  description: "Build things.",
  requiredSkills: ["Rust"],
  location: "London",
  workplace: "hybrid",
  status: "open",
  createdAt: "2026-11-02T00:00:00Z",
  version: "1",
};
const application: ApplicationResponse = {
  id: "app-1",
  candidateId: ada.id,
  candidateName: ada.name,
  jobId: rustJob.id,
  jobTitle: rustJob.title,
  stage: "interviewing",
  createdAt: "2026-11-03T00:00:00Z",
  stageChangedAt: "2026-11-04T00:00:00Z",
  version: "1",
};
const interview: InterviewResponse = {
  id: "int-1",
  applicationId: application.id,
  candidateId: ada.id,
  candidateName: ada.name,
  jobId: rustJob.id,
  jobTitle: rustJob.title,
  kind: "technical",
  scheduledAt: "2099-01-01T09:00:00Z",
  durationMinutes: 60,
  interviewers: ["Tech lead"],
  location: "",
  status: "scheduled",
  feedback: "",
  createdAt: "2026-11-05T00:00:00Z",
  version: "1",
};
const task: CrmTaskResponse = {
  id: "task-1",
  title: "Send Ada the role spec",
  notes: "",
  dueOn: "2026-11-20",
  owner: "alice",
  done: false,
  subject: { kind: "candidate", id: ada.id, name: ada.name },
  createdAt: "2026-11-01T00:00:00Z",
  version: "1",
} as CrmTaskResponse;

const page = <T,>(items: T[]) =>
  HttpResponse.json({ items, total: items.length, limit: 20, offset: 0 });

/** The recruitment API over one candidate, client, job, application, interview and task. */
function recruitmentApi() {
  const queries: Record<string, URLSearchParams[]> = {};
  const record = (name: string, request: Request) => {
    queries[name] = [...(queries[name] ?? []), new URL(request.url).searchParams];
  };
  server.use(
    http.get("*/api/candidates/:id", ({ params }) =>
      params.id === ada.id
        ? HttpResponse.json(ada)
        : HttpResponse.json(refusal("not_found", "no such candidate"), { status: 404 }),
    ),
    http.get("*/api/candidates", () => page([ada])),
    http.get("*/api/clients/:id", () => HttpResponse.json(acme)),
    http.get("*/api/jobs/:id", () => HttpResponse.json(rustJob)),
    http.get("*/api/jobs", ({ request }) => {
      record("jobs", request);
      return page([rustJob]);
    }),
    http.get("*/api/pipeline/applications", ({ request }) => {
      record("applications", request);
      const stage = new URL(request.url).searchParams.get("stage");
      return page(stage && stage !== application.stage ? [] : [application]);
    }),
    http.get("*/api/interviews", ({ request }) => {
      record("interviews", request);
      return page([interview]);
    }),
    http.get("*/api/crm/tasks/mine", ({ request }) => {
      record("myTasks", request);
      return page([task]);
    }),
    http.get("*/api/crm/tasks", ({ request }) => {
      record("tasks", request);
      return page([task]);
    }),
    http.get("*/api/crm/activities", ({ request }) => {
      record("activities", request);
      return page([]);
    }),
  );
  return { queries };
}

test("the app opens on Today: follow-ups due, interviews coming up, and offers out", async () => {
  const api = recruitmentApi();
  renderAt("/recruitment");

  expect(await screen.findByRole("heading", { name: "Today", level: 1 })).toBeInTheDocument();
  const due = await screen.findByRole("region", { name: "Follow-ups due" });
  expect(await within(due).findByText("Send Ada the role spec")).toBeInTheDocument();
  const coming = screen.getByRole("region", { name: "Coming up" });
  expect(await within(coming).findByRole("link", { name: "Ada Lovelace" })).toHaveAttribute(
    "href",
    "/recruitment/candidates/cand-1",
  );
  expect(api.queries.myTasks.at(-1)?.get("due")).toBe("todayOrOverdue");
  await waitFor(() =>
    expect(api.queries.applications?.some((q) => q.get("stage") === "offer")).toBe(true),
  );
});

test("a candidate's page gathers their applications, interviews, follow-ups and history", async () => {
  const api = recruitmentApi();
  renderAt("/recruitment/candidates/cand-1");

  expect(
    await screen.findByRole("heading", { name: "Ada Lovelace", level: 1 }),
  ).toBeInTheDocument();
  const applications = screen.getByRole("region", { name: "Applications" });
  expect(await within(applications).findByRole("link", { name: "Rust Engineer" })).toHaveAttribute(
    "href",
    "/recruitment/jobs/job-1",
  );
  expect(within(applications).getByLabelText("Stage of Ada Lovelace")).toHaveValue("interviewing");
  const followUps = screen.getByRole("region", { name: "Follow-ups" });
  expect(await within(followUps).findByText("Send Ada the role spec")).toBeInTheDocument();

  expect(api.queries.applications.at(-1)?.get("candidateId")).toBe("cand-1");
  expect(api.queries.interviews.at(-1)?.get("candidateId")).toBe("cand-1");
  expect(api.queries.tasks.at(-1)?.get("subjectId")).toBe("cand-1");
  expect(api.queries.activities.at(-1)?.get("subjectKind")).toBe("candidate");
});

test("logging activity from a candidate's page is already about them", async () => {
  recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/candidates/cand-1");

  await user.click(await screen.findByRole("button", { name: "Log activity" }));
  const dialog = await screen.findByRole("dialog", { name: "Log activity" });
  const fixed = within(dialog).getByLabelText("With");
  expect(fixed).toHaveValue("Ada Lovelace · Candidate");
  expect(fixed).toHaveAttribute("readonly");
  expect(within(dialog).queryByRole("button", { name: "Clear with" })).not.toBeInTheDocument();
});

test("a stale link to a candidate says there is no such candidate", async () => {
  recruitmentApi();
  renderAt("/recruitment/candidates/gone");

  expect(await screen.findByRole("heading", { name: "No such candidate" })).toBeInTheDocument();
});

test("a job's page shows its own pipeline board and links to its client", async () => {
  const api = recruitmentApi();
  renderAt("/recruitment/jobs/job-1");

  expect(
    await screen.findByRole("heading", { name: "Rust Engineer", level: 1 }),
  ).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Acme" })).toHaveAttribute(
    "href",
    "/recruitment/clients/client-1",
  );
  const interviewing = await screen.findByRole("region", { name: "Interviewing" });
  expect(within(interviewing).getByRole("link", { name: "Ada Lovelace" })).toBeInTheDocument();
  expect(api.queries.applications.at(-1)?.get("jobId")).toBe("job-1");
});

test("a client's page lists their jobs and contacts", async () => {
  const api = recruitmentApi();
  renderAt("/recruitment/clients/client-1");

  expect(await screen.findByRole("heading", { name: "Acme", level: 1 })).toBeInTheDocument();
  const jobs = screen.getByRole("region", { name: "Jobs" });
  expect(await within(jobs).findByRole("link", { name: "Rust Engineer" })).toBeInTheDocument();
  expect(screen.getByRole("region", { name: "Contacts" })).toHaveTextContent("Wile E.");
  expect(api.queries.jobs.at(-1)?.get("clientId")).toBe("client-1");
  expect(api.queries.activities.at(-1)?.get("clientId")).toBe("client-1");
});

test("the candidates list links each name to the candidate's page", async () => {
  recruitmentApi();
  renderAt("/recruitment/candidates");

  expect(await screen.findByRole("link", { name: "Ada Lovelace" })).toHaveAttribute(
    "href",
    "/recruitment/candidates/cand-1",
  );
});

test("scheduling an interview from a candidate's page fixes the candidate and offers only their jobs", async () => {
  const api = recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/candidates/cand-1");

  await user.click(await screen.findByRole("button", { name: "Schedule interview" }));
  const dialog = await screen.findByRole("dialog", { name: "Schedule interview" });
  const candidate = within(dialog).getByLabelText("Candidate");
  expect(candidate).toHaveValue("Ada Lovelace");
  expect(candidate).toHaveAttribute("readonly");
  expect(await within(dialog).findByRole("option", { name: "Rust Engineer" })).toBeInTheDocument();
  expect(api.queries.applications.at(-1)?.get("candidateId")).toBe("cand-1");
});

test("putting a candidate forward from their page fixes the candidate", async () => {
  recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/candidates/cand-1");

  await user.click(await screen.findByRole("button", { name: "Put forward" }));
  const dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByLabelText("Candidate")).toHaveAttribute("readonly");
  expect(within(dialog).getByLabelText("Job")).not.toHaveAttribute("readonly");
});

test("adding a candidate from a job's page fixes the job", async () => {
  recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/jobs/job-1");

  await user.click(await screen.findByRole("button", { name: "Add candidate" }));
  const dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByLabelText("Job")).toHaveValue("Rust Engineer");
  expect(within(dialog).getByLabelText("Job")).toHaveAttribute("readonly");
});

test("opening a job from a client's page fixes the client", async () => {
  recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/clients/client-1");

  await user.click(await screen.findByRole("button", { name: "Open job" }));
  const dialog = await screen.findByRole("dialog", { name: "Open job" });
  expect(within(dialog).getByLabelText("Client")).toHaveValue("Acme");
  expect(within(dialog).getByLabelText("Client")).toHaveAttribute("readonly");
});

test("a follow-up from a client's page is fixed to the client", async () => {
  recruitmentApi();
  const user = userEvent.setup();
  renderAt("/recruitment/clients/client-1");

  await user.click(await screen.findByRole("button", { name: "Add follow-up" }));
  const dialog = await screen.findByRole("dialog");
  expect(within(dialog).getByLabelText("About (optional)")).toHaveAttribute("readonly");
  expect(within(dialog).queryByRole("button", { name: /Clear/ })).not.toBeInTheDocument();
});
