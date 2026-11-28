import type { ApplicationResponse, MoveApplicationRequest } from "@/api";
import { renderAt } from "@/test/render-app";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

function application(n: number, changes: Partial<ApplicationResponse> = {}): ApplicationResponse {
  return {
    id: `app-${n}`,
    candidateId: `cand-${n}`,
    candidateName: `Candidate ${n}`,
    jobId: "job-1",
    jobTitle: "Rust Engineer",
    stage: "sourced",
    createdAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
    stageChangedAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
    version: "1",
    ...changes,
  };
}

function pipelineApi(items: ApplicationResponse[]) {
  const moves: { id: string; body: MoveApplicationRequest; ifMatch: string | null }[] = [];
  const queries: URLSearchParams[] = [];
  server.use(
    http.get("*/api/jobs", () => HttpResponse.json({ items: [], total: 0, limit: 100, offset: 0 })),
    http.get("*/api/pipeline/applications", ({ request }) => {
      queries.push(new URL(request.url).searchParams);
      return HttpResponse.json({ items, total: items.length, limit: 100, offset: 0 });
    }),
    http.put("*/api/pipeline/applications/:id/stage", async ({ params, request }) => {
      const body = (await request.json()) as MoveApplicationRequest;
      moves.push({ id: String(params.id), body, ifMatch: request.headers.get("If-Match") });
      const at = items.findIndex((a) => a.id === params.id);
      items[at] = {
        ...items[at],
        stage: body.stage,
        salary: body.salary ?? items[at].salary,
        version: "2",
      };
      return HttpResponse.json(items[at], { headers: { ETag: '"2"' } });
    }),
  );
  return { moves, queries };
}

test("the board shows each application in its stage's column", async () => {
  pipelineApi([application(1), application(2, { stage: "offer", salary: 90000 })]);
  renderAt("/recruitment/pipeline");

  const offer = await screen.findByRole("region", { name: "Offer" });
  expect(within(offer).getByText("Candidate 2")).toBeInTheDocument();
  const sourced = screen.getByRole("region", { name: "Sourced" });
  expect(within(sourced).getByText("Candidate 1")).toBeInTheDocument();
});

test("the job in the URL narrows the board", async () => {
  const { queries } = pipelineApi([application(1)]);
  renderAt("/recruitment/pipeline?jobId=job-1");
  await screen.findByText("Candidate 1");
  expect(queries.at(-1)?.get("jobId")).toBe("job-1");
});

test("moving to offer asks for the salary and sends it with If-Match", async () => {
  const { moves } = pipelineApi([application(1, { stage: "interviewing" })]);
  const user = userEvent.setup();
  renderAt("/recruitment/pipeline");

  await user.selectOptions(
    await screen.findByRole("combobox", { name: "Stage of Candidate 1" }),
    "offer",
  );
  const dialog = await screen.findByRole("dialog");
  await user.type(within(dialog).getByLabelText("Offered yearly salary"), "95000");
  await user.click(within(dialog).getByRole("button", { name: "Move to Offer" }));

  await waitFor(() =>
    expect(moves).toEqual([
      { id: "app-1", body: { stage: "offer", salary: 95000 }, ifMatch: '"1"' },
    ]),
  );
  const offer = await screen.findByRole("region", { name: "Offer" });
  expect(await within(offer).findByText("Candidate 1")).toBeInTheDocument();
});

test("dragging a card onto another column moves the application there", async () => {
  const { moves } = pipelineApi([application(1)]);
  renderAt("/recruitment/pipeline");

  const card = (await screen.findByText("Candidate 1")).closest("[draggable]");
  if (!card) throw new Error("card is not draggable");
  const data = new Map<string, string>();
  const dataTransfer = {
    get types() {
      return [...data.keys()];
    },
    setData: (type: string, value: string) => data.set(type, value),
    getData: (type: string) => data.get(type) ?? "",
    effectAllowed: "",
    dropEffect: "",
  };
  const screened = screen.getByRole("region", { name: "Screened" });
  fireEvent.dragStart(card, { dataTransfer });
  fireEvent.dragOver(screened, { dataTransfer });
  fireEvent.drop(screened, { dataTransfer });

  await waitFor(() =>
    expect(moves).toEqual([{ id: "app-1", body: { stage: "screened" }, ifMatch: '"1"' }]),
  );
  expect(await within(screened).findByText("Candidate 1")).toBeInTheDocument();
});
