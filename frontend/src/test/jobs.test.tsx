import type { ClientResponse, JobRequest, JobResponse } from "@/api";
import { refusal } from "@/test/fixtures";
import { renderAt } from "@/test/render-app";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { http, HttpResponse } from "msw";
import { expect, test } from "vitest";
import { server } from "../../vitest.setup";

const clients: ClientResponse[] = [1, 2].map((n) => ({
  id: `client-${n}`,
  name: `Client ${n}`,
  feeBasisPoints: 2000,
  status: "active",
  notes: "",
  contacts: [],
  createdAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
  version: "1",
}));

function job(n: number, changes: Partial<JobResponse> = {}): JobResponse {
  return {
    id: `job-${n}`,
    clientId: "client-1",
    clientName: "Client 1",
    title: `Job ${n}`,
    description: "",
    requiredSkills: ["Rust"],
    salaryMin: 60000,
    salaryMax: 75000,
    location: "London",
    workplace: "hybrid",
    status: "open",
    createdAt: new Date(Date.UTC(2026, 0, n)).toISOString(),
    version: "1",
    ...changes,
  };
}

function jobsApi(items: JobResponse[]) {
  const sent: { body: JobRequest; ifMatch: string | null }[] = [];
  const queries: URLSearchParams[] = [];
  server.use(
    http.get("*/api/clients", () =>
      HttpResponse.json({ items: clients, total: clients.length, limit: 100, offset: 0 }),
    ),
    http.get("*/api/jobs", ({ request }) => {
      const query = new URL(request.url).searchParams;
      queries.push(query);
      const status = query.get("status");
      const found = items.filter((j) => !status || j.status === status);
      return HttpResponse.json({ items: found, total: found.length, limit: 20, offset: 0 });
    }),
    http.get("*/api/jobs/:id", ({ params }) => {
      const found = items.find((j) => j.id === params.id);
      return HttpResponse.json(found, { headers: { ETag: `"${found?.version}"` } });
    }),
    http.post("*/api/jobs", async ({ request }) => {
      const body = (await request.json()) as JobRequest;
      sent.push({ body, ifMatch: null });
      if (body.salaryMin != null && body.salaryMax != null && body.salaryMin > body.salaryMax) {
        return HttpResponse.json(
          refusal(
            "validation_error",
            "the band's minimum must not exceed its maximum",
            "salaryMin",
          ),
          { status: 422 },
        );
      }
      const created = job(items.length + 1, {
        ...body,
        clientName: clients.find((c) => c.id === body.clientId)?.name,
        requiredSkills: (body.requiredSkills ?? []).map((s) => s.trim()).filter(Boolean),
        status: body.status ?? "open",
        workplace: body.workplace ?? "onsite",
      } as Partial<JobResponse>);
      items.push(created);
      return HttpResponse.json(created, { headers: { ETag: '"1"' } });
    }),
    http.put("*/api/jobs/:id", async ({ params, request }) => {
      const index = items.findIndex((j) => j.id === params.id);
      const ifMatch = request.headers.get("If-Match");
      const body = (await request.json()) as JobRequest;
      sent.push({ body, ifMatch });
      const current = items[index];
      if (ifMatch !== `"${current.version}"`) {
        return HttpResponse.json(refusal("precondition_failed", "changed"), { status: 412 });
      }
      const updated = {
        ...current,
        ...body,
        version: String(Number(current.version) + 1),
      } as JobResponse;
      items[index] = updated;
      return HttpResponse.json(updated, { headers: { ETag: `"${updated.version}"` } });
    }),
  );
  return { sent, queries };
}

test("the jobs page lists each job's client, status, skills and salary band", async () => {
  jobsApi([job(1), job(2, { status: "on_hold", clientName: "Client 2", requiredSkills: ["Go"] })]);

  renderAt("/recruitment/jobs");

  const row = (await screen.findByText("Job 2")).closest("tr") as HTMLElement;
  expect(within(row).getByText("Client 2")).toBeInTheDocument();
  expect(within(row).getByText("On hold")).toBeInTheDocument();
  expect(within(row).getByText("Go")).toBeInTheDocument();
  expect(within(row).getByText(/60,000.75,000/)).toBeInTheDocument();
});

test("filtering by status is sent to the server", async () => {
  const { queries } = jobsApi([job(1), job(2, { status: "filled" })]);
  const user = userEvent.setup();
  renderAt("/recruitment/jobs");
  await screen.findByText("Job 2");

  await user.selectOptions(screen.getByLabelText("Status"), "filled");

  await waitFor(() => expect(screen.queryByText("Job 1")).not.toBeInTheDocument());
  expect(queries.at(-1)?.get("status")).toBe("filled");
});

test("a new job is opened for a chosen client with its skills and band", async () => {
  const { sent } = jobsApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/jobs");
  await screen.findByText("No jobs match.");

  await user.click(screen.getByRole("button", { name: "Open job" }));
  const dialog = await screen.findByRole("dialog");
  await within(dialog).findByRole("option", { name: "Client 2" });
  await user.selectOptions(within(dialog).getByLabelText("Client"), "client-2");
  await user.type(within(dialog).getByLabelText("Job title"), "Platform Engineer");
  await user.type(within(dialog).getByLabelText("Required skills"), "Rust, Kubernetes");
  await user.type(within(dialog).getByLabelText("Salary from (yearly)"), "80000");
  await user.type(within(dialog).getByLabelText("Salary to (yearly)"), "95000");
  await user.click(within(dialog).getByRole("button", { name: "Open job" }));

  expect(await screen.findByText("Platform Engineer")).toBeInTheDocument();
  expect(sent[0].body).toMatchObject({
    clientId: "client-2",
    title: "Platform Engineer",
    salaryMin: 80000,
    salaryMax: 95000,
    status: "open",
  });
  expect(sent[0].body.requiredSkills?.map((s) => s.trim())).toEqual(["Rust", "Kubernetes"]);
});

test("the server's refusal of the salary band shows on its input", async () => {
  jobsApi([]);
  const user = userEvent.setup();
  renderAt("/recruitment/jobs");
  await screen.findByText("No jobs match.");

  await user.click(screen.getByRole("button", { name: "Open job" }));
  const dialog = await screen.findByRole("dialog");
  await within(dialog).findByRole("option", { name: "Client 1" });
  await user.selectOptions(within(dialog).getByLabelText("Client"), "client-1");
  await user.type(within(dialog).getByLabelText("Job title"), "Engineer");
  await user.type(within(dialog).getByLabelText("Salary from (yearly)"), "90000");
  await user.type(within(dialog).getByLabelText("Salary to (yearly)"), "50000");
  await user.click(within(dialog).getByRole("button", { name: "Open job" }));

  expect(
    await screen.findByText("the band's minimum must not exceed its maximum"),
  ).toBeInTheDocument();
});

test("marking a job filled sends If-Match with the version last read", async () => {
  const { sent } = jobsApi([job(1)]);
  const user = userEvent.setup();
  renderAt("/recruitment/jobs");

  await user.click(await screen.findByRole("button", { name: "Edit Job 1" }));
  const dialog = await screen.findByRole("dialog");
  await user.selectOptions(within(dialog).getByLabelText("Status"), "filled");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));

  await waitFor(() => expect(screen.getByText("Filled")).toBeInTheDocument());
  expect(sent[0].ifMatch).toBe('"1"');
  expect(sent[0].body.status).toBe("filled");
});
