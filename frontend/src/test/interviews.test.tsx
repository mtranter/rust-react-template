import type {
  ApplicationResponse,
  InterviewResponse,
  RecordOutcomeRequest,
  ScheduleInterviewRequest,
} from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

const applications: ApplicationResponse[] = [
  ["app-1", "Ada Lovelace", "interviewing"],
  ["app-2", "Brian Kernighan", "placed"],
].map(([id, candidateName, stage]) => ({
  id,
  candidateId: `cand-${id}`,
  candidateName,
  jobId: "job-1",
  jobTitle: "Staff Engineer",
  stage: stage as ApplicationResponse["stage"],
  createdAt: "2026-11-01T09:00:00Z",
  stageChangedAt: "2026-11-02T09:00:00Z",
  version: "1",
}));

function interview(n: number, changes: Partial<InterviewResponse> = {}): InterviewResponse {
  return {
    id: `interview-${n}`,
    applicationId: "app-1",
    candidateId: "cand-app-1",
    jobId: "job-1",
    candidateName: "Ada Lovelace",
    jobTitle: "Staff Engineer",
    kind: "video",
    scheduledAt: new Date(Date.UTC(2026, 11, n, 10)).toISOString(),
    durationMinutes: 45,
    interviewers: ["Grace Hopper"],
    location: "",
    status: "scheduled",
    feedback: "",
    createdAt: "2026-11-20T09:00:00Z",
    version: "1",
    ...changes,
  };
}

function interviewsApi(items: InterviewResponse[]) {
  const scheduled: ScheduleInterviewRequest[] = [];
  const recorded: { body: RecordOutcomeRequest; ifMatch: string | null }[] = [];
  const cancelled: (string | null)[] = [];
  const queries: URLSearchParams[] = [];
  const answer = (i: InterviewResponse) =>
    HttpResponse.json(i, { headers: { ETag: `"${i.version}"` } });
  server.use(
    http.get("*/api/pipeline/applications", () =>
      HttpResponse.json({ items: applications, total: 2, limit: 100, offset: 0 }),
    ),
    http.get("*/api/interviews", ({ request }) => {
      const query = new URL(request.url).searchParams;
      queries.push(query);
      const status = query.get("status");
      const found = items.filter((i) => !status || i.status === status);
      return HttpResponse.json({ items: found, total: found.length, limit: 20, offset: 0 });
    }),
    http.get("*/api/interviews/:id", ({ params }) =>
      answer(items.find((i) => i.id === params.id) as InterviewResponse),
    ),
    http.post("*/api/interviews", async ({ request }) => {
      const body = (await request.json()) as ScheduleInterviewRequest;
      scheduled.push(body);
      if (!body.durationMinutes || body.durationMinutes < 5) {
        return HttpResponse.json(
          refusal(
            "validation_error",
            "duration must be between 5 and 480 minutes",
            "durationMinutes",
          ),
          { status: 422 },
        );
      }
      const created = interview(items.length + 1, { ...body } as Partial<InterviewResponse>);
      items.push(created);
      return answer(created);
    }),
    http.put("*/api/interviews/:id/outcome", async ({ params, request }) => {
      const index = items.findIndex((i) => i.id === params.id);
      const ifMatch = request.headers.get("If-Match");
      const body = (await request.json()) as RecordOutcomeRequest;
      recorded.push({ body, ifMatch });
      if (ifMatch !== `"${items[index].version}"`) {
        return HttpResponse.json(refusal("precondition_failed", "changed"), { status: 412 });
      }
      items[index] = {
        ...items[index],
        ...body,
        status: "completed",
        version: String(Number(items[index].version) + 1),
      };
      return answer(items[index]);
    }),
    http.post("*/api/interviews/:id/cancel", ({ params, request }) => {
      const index = items.findIndex((i) => i.id === params.id);
      cancelled.push(request.headers.get("If-Match"));
      items[index] = { ...items[index], status: "cancelled", version: "2" };
      return answer(items[index]);
    }),
  );
  return { scheduled, recorded, cancelled, queries };
}

test("the interviews page lists each interview's candidate, job, kind and status", async () => {
  interviewsApi([
    interview(1),
    interview(2, {
      candidateName: "Brian Kernighan",
      status: "completed",
      outcome: "rejected",
      kind: "technical",
    }),
  ]);

  renderAt("/recruitment/interviews");

  const row = (await screen.findByText("Brian Kernighan")).closest("tr") as HTMLElement;
  expect(within(row).getByText("Staff Engineer")).toBeInTheDocument();
  expect(within(row).getByText("Technical")).toBeInTheDocument();
  expect(within(row).getByText("Rejected")).toBeInTheDocument();
  expect(screen.getAllByRole("link", { name: "Interviews" }).length).toBeGreaterThan(0);
});

test("filtering by status is sent to the server", async () => {
  const { queries } = interviewsApi([interview(1), interview(2, { status: "cancelled" })]);
  const user = userEvent.setup();
  renderAt("/recruitment/interviews");
  await screen.findAllByText("Ada Lovelace");

  await user.selectOptions(screen.getByLabelText("Status"), "cancelled");

  await waitFor(() => expect(queries.at(-1)?.get("status")).toBe("cancelled"));
});

test("an interview is scheduled for an open application, and a server error lands on its field", async () => {
  const { scheduled } = interviewsApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/interviews");
  await screen.findByText("No interviews match.");

  await user.click(screen.getByRole("button", { name: "Schedule interview" }));
  const dialog = await screen.findByRole("dialog");
  await within(dialog).findByRole("option", { name: "Ada Lovelace · Staff Engineer" });
  expect(within(dialog).queryByRole("option", { name: /Brian Kernighan/ })).not.toBeInTheDocument();
  await user.selectOptions(within(dialog).getByLabelText("Application"), "app-1");
  await user.type(within(dialog).getByLabelText("When"), "2026-12-03T14:00");
  await user.clear(within(dialog).getByLabelText("Duration (minutes)"));
  await user.type(within(dialog).getByLabelText("Duration (minutes)"), "1");
  await user.type(within(dialog).getByLabelText("Interviewers"), "Grace Hopper, Linus");
  await user.click(within(dialog).getByRole("button", { name: "Schedule" }));

  expect(await within(dialog).findByText(/between 5 and 480/)).toBeInTheDocument();

  await user.clear(within(dialog).getByLabelText("Duration (minutes)"));
  await user.type(within(dialog).getByLabelText("Duration (minutes)"), "60");
  await user.click(within(dialog).getByRole("button", { name: "Schedule" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(scheduled.at(-1)).toMatchObject({
    applicationId: "app-1",
    durationMinutes: 60,
    interviewers: ["Grace Hopper", "Linus"],
  });
  expect(scheduled.at(-1)?.scheduledAt).toMatch(/Z$/);
});

test("recording an outcome sends the version read and its feedback", async () => {
  const { recorded } = interviewsApi([interview(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/interviews");

  await user.click(
    await screen.findByRole("button", { name: "Record the outcome for Ada Lovelace" }),
  );
  const dialog = await screen.findByRole("dialog");
  await user.selectOptions(within(dialog).getByLabelText("Outcome"), "on_hold");
  await user.type(within(dialog).getByLabelText("Feedback"), "Strong, waiting on references");
  await user.click(within(dialog).getByRole("button", { name: "Save outcome" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(recorded).toEqual([
    {
      body: { outcome: "on_hold", feedback: "Strong, waiting on references" },
      ifMatch: '"1"',
    },
  ]);
  expect(await screen.findByText("On hold")).toBeInTheDocument();
});

test("a scheduled interview is cancelled after confirming", async () => {
  const { cancelled } = interviewsApi([interview(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/interviews");

  await user.click(
    await screen.findByRole("button", { name: "Cancel the interview with Ada Lovelace" }),
  );
  await user.click(await screen.findByRole("button", { name: "Cancel interview" }));

  const row = (await screen.findByText("Ada Lovelace")).closest("tr") as HTMLElement;
  expect(await within(row).findByText("Cancelled")).toBeInTheDocument();
  expect(cancelled).toEqual(['"1"']);
});
