import type { CrmActivityResponse, CrmLeadResponse, CrmTaskResponse } from "@/api";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

const page = <T,>(items: T[]) => ({ items, total: items.length, limit: 20, offset: 0 });

const activity: CrmActivityResponse = {
  id: "a-1",
  subject: { kind: "contact", id: "p-1", clientId: "c-1", name: "Fiona", clientName: "Acme" },
  kind: "call",
  summary: "Hiring plan chat",
  body: "",
  occurredAt: "2026-01-02T10:00:00Z",
  loggedBy: "alice",
  createdAt: "2026-01-02T10:00:00Z",
  version: "1",
};

function task(changes: Partial<CrmTaskResponse> = {}): CrmTaskResponse {
  return {
    id: "t-1",
    title: "Send Ada the spec",
    notes: "",
    dueOn: "2020-01-01",
    owner: "alice",
    done: false,
    createdAt: "2020-01-01T00:00:00Z",
    version: "3",
    ...changes,
  };
}

function lead(changes: Partial<CrmLeadResponse> = {}): CrmLeadResponse {
  return {
    id: "l-1",
    company: "Globex",
    owner: "alice",
    notes: "",
    stage: "prospect",
    estimatedValue: 25000,
    createdAt: "2026-01-01T00:00:00Z",
    version: "1",
    ...changes,
  };
}

test("the activity timeline names whom each activity was with", async () => {
  server.use(http.get("*/api/crm/activities", () => HttpResponse.json(page([activity]))));
  renderAt("/recruitment/activity");
  const timeline = await screen.findByRole("region", { name: "Activity timeline" });
  expect(within(timeline).getByText("Hiring plan chat")).toBeInTheDocument();
  expect(within(timeline).getByText(/Contact: Fiona \(Acme\)/)).toBeInTheDocument();
});

test("my overdue task is shown and completed at its version", async () => {
  const sent: { body: unknown; ifMatch: string | null }[] = [];
  server.use(
    http.get("*/api/crm/tasks/mine", () => HttpResponse.json(page([task()]))),
    http.put("*/api/crm/tasks/:id/done", async ({ request }) => {
      sent.push({ body: await request.json(), ifMatch: request.headers.get("If-Match") });
      return HttpResponse.json(task({ done: true, version: "4" }));
    }),
  );
  renderAt("/recruitment/tasks");
  expect(await screen.findByText(/^Overdue since/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("checkbox", { name: "Complete Send Ada the spec" }));
  await waitFor(() => expect(sent).toEqual([{ body: { done: true }, ifMatch: '"3"' }]));
});

test("a lead is moved along the pipeline board", async () => {
  const sent: unknown[] = [];
  server.use(
    http.get("*/api/crm/leads", () => HttpResponse.json(page([lead()]))),
    http.put("*/api/crm/leads/:id/stage", async ({ request }) => {
      sent.push(await request.json());
      return HttpResponse.json(lead({ stage: "contacted", version: "2" }));
    }),
  );
  renderAt("/recruitment/leads");
  const prospects = await screen.findByRole("region", { name: "Prospect" });
  await userEvent.selectOptions(
    within(prospects).getByRole("combobox", { name: "Stage of Globex" }),
    "contacted",
  );
  await waitFor(() => expect(sent).toEqual([{ stage: "contacted" }]));
});
